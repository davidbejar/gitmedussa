//! The right side of the screen in Diff view: the product's diff view showing what the selected
//! commit did to the file.
//!
//! The pane owns a diff view and, for it, a details worker of its own (the page's worker follows
//! the graph's selection and its generations belong to the details panel). A selected row is shown
//! in three steps: the view shows the file loading under the row's own header; the screen's
//! source reads the two sides from the commit's trees ([`super::sides`]); the worker is asked for
//! the diff of that request. Its replies, the controls of the diff view ("Load anyway", "Ignore
//! whitespace", "Compute MD5") and the size limit and binary refusal all go through the code the
//! graph's diff uses ([`crate::graph::file_diff`]), not a copy of it.

use super::chunk::Row;
use super::sides::Sides;
use super::source::SidesJob;
use super::text::lossy;
use crate::diff::{
    ChangeStatus, DiffBody, DiffChoices, DiffDocument, DiffEvent, DiffHeader, DiffView,
};
use crate::graph::file_diff;
use crate::graph::DetailsPort;
use gitmedussa_core::{Error, FileEvent, FileLogStatus, FileRequest, Generation};
use gpui::{App, Entity, SharedString};

/// The row that is shown, and where its diff stands.
struct Shown {
    /// The row's job; `None` for a request that the extra row's owner made.
    job: Option<SidesJob>,
    header: DiffHeader,
    /// The request, once the sides are known.
    request: Option<FileRequest>,
    /// The worker's generation of the request: only its replies are taken.
    generation: Generation,
}

/// What the pane shows and asks.
pub struct DiffPane {
    view: Entity<DiffView>,
    worker: Option<Box<dyn DetailsPort>>,
    shown: Option<Shown>,
    /// The number of the last job given out.
    last_job: u64,
}

/// The status of the diff view for a row of the history.
pub fn change_status(status: FileLogStatus) -> ChangeStatus {
    match status {
        FileLogStatus::Added => ChangeStatus::Added,
        FileLogStatus::Modified => ChangeStatus::Modified,
        FileLogStatus::Deleted => ChangeStatus::Deleted,
        FileLogStatus::Renamed => ChangeStatus::Renamed,
        FileLogStatus::Copied => ChangeStatus::Copied,
        FileLogStatus::TypeChanged => ChangeStatus::TypeChanged,
    }
}

/// The header of the diff view for `row`: the row's own path, and where a rename or a copy came
/// from.
pub fn header_of(row: &Row<'_>) -> DiffHeader {
    let header = DiffHeader::new(lossy(row.path()).into_owned(), change_status(row.status()));
    match row.old_path() {
        Some(old) => header.with_old_path(lossy(old).into_owned()),
        None => header,
    }
}

impl DiffPane {
    /// A pane showing `view`, asking `worker` for diffs. With no worker (a window opened without
    /// one) a row's diff is "not available".
    pub fn new(view: Entity<DiffView>, worker: Option<Box<dyn DetailsPort>>) -> DiffPane {
        DiffPane {
            view,
            worker,
            shown: None,
            last_job: 0,
        }
    }

    /// The diff view.
    pub fn view(&self) -> &Entity<DiffView> {
        &self.view
    }

    /// Shows `row` loading and returns the job to read its sides.
    pub fn show(&mut self, row: &Row<'_>, cx: &mut App) -> SidesJob {
        self.last_job += 1;
        let job = SidesJob {
            job: self.last_job,
            commit: row.id(),
            parent: row.first_parent(),
            status: row.status(),
            path: row.path().to_vec(),
            old_path: row.old_path().map(<[u8]>::to_vec),
        };
        let header = header_of(row);
        self.shown = Some(Shown {
            job: Some(job.clone()),
            header: header.clone(),
            request: None,
            generation: 0,
        });
        self.view.update(cx, |view, cx| {
            view.set_document(DiffDocument::loading(header), cx)
        });
        job
    }

    /// Shows nothing for the selection (the row is not a commit): the worker lets go of the file.
    pub fn show_nothing(&mut self, text: SharedString, cx: &mut App) {
        self.shown = None;
        if let Some(worker) = &self.worker {
            worker.release_file();
        }
        let header = DiffHeader::new("", ChangeStatus::Modified);
        self.view.update(cx, |view, cx| {
            view.set_document(DiffDocument::new(header, DiffBody::Unavailable(text)), cx)
        });
    }

    /// Shows `document`, which is not a commit's: the worker lets go of the file.
    pub fn show_document(&mut self, document: DiffDocument, cx: &mut App) {
        self.shown = None;
        if let Some(worker) = &self.worker {
            worker.release_file();
        }
        self.view
            .update(cx, |view, cx| view.set_document(document, cx));
    }

    /// Asks the worker for `request`, which is not a commit row's, and shows it loading under
    /// `header`. The controls of the view are then answered as for a row. False when the pane has
    /// no worker (the document says so instead).
    pub fn show_request(&mut self, header: DiffHeader, request: FileRequest, cx: &mut App) -> bool {
        let Some(worker) = &self.worker else {
            let body = DiffBody::Unavailable("The diff cannot be read in this window.".into());
            self.show_document(DiffDocument::new(header, body), cx);
            return false;
        };
        let generation = worker.request_file(request.clone());
        self.shown = Some(Shown {
            job: None,
            header: header.clone(),
            request: Some(request),
            generation,
        });
        self.view.update(cx, |view, cx| {
            view.set_document(DiffDocument::loading(header), cx)
        });
        true
    }

    /// The sides of job `job` were read (or could not be). An answer to a row that is not the one
    /// shown is dropped.
    pub fn sides_arrived(
        &mut self,
        job: u64,
        result: Result<Sides, Error>,
        choices: DiffChoices,
        cx: &mut App,
    ) {
        let Some(shown) = self
            .shown
            .as_mut()
            .filter(|shown| shown.job.as_ref().is_some_and(|shown| shown.job == job))
        else {
            return;
        };
        let body = match &result {
            Err(Error::Cancelled { .. }) => return,
            Err(error) => DiffBody::Error(error.to_string().into()),
            Ok(sides) if sides.old.is_none() && sides.new.is_none() => DiffBody::Missing,
            Ok(_) if self.worker.is_none() => {
                DiffBody::Unavailable("The diff cannot be read in this window.".into())
            }
            Ok(_) => DiffBody::Loading,
        };
        if !matches!(body, DiffBody::Loading) {
            let document = DiffDocument::new(shown.header.clone(), body);
            self.view
                .update(cx, |view, cx| view.set_document(document, cx));
            return;
        }
        let (Ok(sides), Some(worker)) = (result, &self.worker) else {
            return;
        };
        let Some(request) = shown
            .job
            .as_ref()
            .map(|job| job.request(sides, choices.ignore_whitespace))
        else {
            return;
        };
        shown.generation = worker.request_file(request.clone());
        shown.request = Some(request);
    }

    /// A reply of the worker's file slot: shown when it answers the request of the row shown, and
    /// dropped otherwise.
    pub fn file_event(&mut self, event: FileEvent, cx: &mut App) {
        let shown = self
            .shown
            .as_ref()
            .filter(|shown| shown.generation == event.generation && shown.request.is_some());
        match shown {
            Some(Shown {
                header,
                request: Some(request),
                ..
            }) => file_diff::show_reply(&self.view, header, request, event.reply, cx),
            _ => file_diff::discard(event.reply, cx),
        }
    }

    /// A control of the diff view that needs the worker.
    pub fn diff_event(&mut self, event: &DiffEvent, cx: &mut App) {
        let (Some(worker), Some(shown)) = (&self.worker, &mut self.shown) else {
            return;
        };
        let Some(request) = &mut shown.request else {
            return;
        };
        file_diff::answer_event(
            &self.view,
            &shown.header,
            request,
            &mut shown.generation,
            worker.as_ref(),
            event,
            cx,
        );
    }

    /// The worker's requests so far, for tests of the screen: the request of the row shown.
    pub fn request(&self) -> Option<&FileRequest> {
        self.shown.as_ref()?.request.as_ref()
    }
}
