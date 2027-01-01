//! File contents for the diff view: "diff this changed file" and "MD5 of this blob".
//!
//! See the module documentation of [`crate::details`] for the threads and the generation rule.

use std::io::{self, Read};

use crate::changes::{ChangeStatus, ChangedFile, LineCounts};
use crate::diff::{
    BINARY_SNIFF_LEN, DiffOptions, FileDiff, MAX_SIDE_BYTES, Md5Digest, SizeCheck, SizeLimit,
    count_lines, is_binary, md5_of_reader,
};
use crate::error::{Error, Result};
use crate::git::{CancelTicket, ObjectKind, ObjectReader};
use crate::oid::ObjectId;

use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use super::{FileJob, Generation, OPEN_COMMAND, RepoSource, Shared, SharedFileSink};

/// The mode of a submodule entry (a "gitlink").
pub const MODE_SUBMODULE: u32 = 0o160000;

/// "Diff this file": one changed file of a commit, as the changed-file list has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRequest {
    /// The commit the file belongs to (for the caller's bookkeeping; the worker reads only the
    /// blobs).
    pub commit: ObjectId,
    /// The path, bytes as Git has them (for the caller's bookkeeping).
    pub path: Box<[u8]>,
    /// How the file changed.
    pub status: ChangeStatus,
    /// The blob before the commit; `None` for an added file.
    pub old_blob: Option<ObjectId>,
    /// The blob after the commit; `None` for a deleted file.
    pub new_blob: Option<ObjectId>,
    /// The mode before the commit; 0 for an added file.
    pub old_mode: u32,
    /// The mode after the commit; 0 for a deleted file.
    pub new_mode: u32,
    /// The line counts as the list has them: [`LineCounts::Binary`] or [`LineCounts::Text`] are
    /// final and trusted (a binary file is not read at all); [`LineCounts::Pending`] means the
    /// content is looked at.
    pub counts: LineCounts,
    /// Compare lines ignoring whitespace (`git diff -w`).
    pub ignore_whitespace: bool,
    /// "Load anyway": skip the size and line limits (not [`MAX_FORCED_LINES`], nor what the
    /// engine cannot hold).
    pub force: bool,
}

impl FileRequest {
    /// The request for one file of the changed-file list of `commit`, without ignoring
    /// whitespace and within the limits.
    pub fn new(commit: ObjectId, file: &ChangedFile<'_>) -> FileRequest {
        FileRequest {
            commit,
            path: file.path().into(),
            status: file.status(),
            old_blob: file.old_blob(),
            new_blob: file.new_blob(),
            old_mode: file.old_mode(),
            new_mode: file.new_mode(),
            counts: file.line_counts(),
            ignore_whitespace: false,
            force: false,
        }
    }
}

/// Why a file shows no difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnchangedReason {
    /// Both sides are the same blob (a mode-only change): nothing was read.
    SameBlob,
    /// The contents differ only in whitespace, and whitespace is ignored.
    Whitespace,
}

/// A computed text diff and the two contents it was computed from. [`FileDiff`] holds no text:
/// its accessors take these buffers.
#[derive(Debug)]
pub struct TextDiff {
    /// The diff, computed with the default context ([`FileDiff::set_context`] changes it).
    pub diff: FileDiff,
    /// The old content; empty when there is no old side ([`FileDiff::status`] tells).
    pub old: Vec<u8>,
    /// The new content; empty when there is no new side.
    pub new: Vec<u8>,
}

/// What a file request ends with: exactly one per request that is not superseded.
#[derive(Debug)]
pub enum DiffOutcome {
    /// The text diff.
    Text(Box<TextDiff>),
    /// Nothing to show; see the reason.
    Unchanged(UnchangedReason),
    /// A binary file: sizes only (`None` for an absent side).
    Binary {
        /// The old size in bytes.
        old_size: Option<u64>,
        /// The new size in bytes.
        new_size: Option<u64>,
    },
    /// Over the size or line limit: not computed.
    TooLarge {
        /// The old size in bytes.
        old_size: Option<u64>,
        /// The new size in bytes.
        new_size: Option<u64>,
        /// The lines of both sides together, when they were counted (over the line limit).
        lines: Option<u64>,
        /// Whether "Load anyway" can help: `false` when a side is too large for the diff engine
        /// at all.
        forcible: bool,
    },
    /// A submodule entry: two commit ids of another repository.
    Submodule {
        /// The old commit of the submodule.
        old: Option<ObjectId>,
        /// The new commit of the submodule.
        new: Option<ObjectId>,
    },
    /// A blob is not in the repository (a shallow or partial clone): show nothing loud.
    Missing,
    /// Git failed. Never [`Error::Cancelled`].
    Failed(Error),
}

/// One reply about file contents.
#[derive(Debug)]
pub enum FileReply {
    /// The answer to [`DetailsWorker::request_file`](super::DetailsWorker::request_file).
    Diff(DiffOutcome),
    /// The answer to [`DetailsWorker::request_md5`](super::DetailsWorker::request_md5): the
    /// digest, `None` if the repository has no such blob.
    Md5 {
        /// The blob asked about.
        blob: ObjectId,
        /// Its MD5.
        digest: Result<Option<Md5Digest>>,
    },
}

/// A file reply and the generation of the file request it belongs to.
#[derive(Debug)]
pub struct FileEvent {
    /// The generation of the file request
    /// ([`DetailsWorker::request_file`](super::DetailsWorker::request_file)).
    pub generation: Generation,
    /// The reply.
    pub reply: FileReply,
}

/// The words for errors of the content reads.
const COMMAND: &str = "git cat-file --batch";

/// The name of the compute thread, also the command of its errors.
const COMPUTE_THREAD: &str = "file-diff-compute";

/// The decision from the sizes alone (`None` for an absent side), before any content is read:
/// `Some` answers the request, `None` means read the contents.
///
/// In order: a final binary count answers [`DiffOutcome::Binary`] (forced or not, whatever the
/// size); a side larger than the engine can address ([`MAX_SIDE_BYTES`]) is too large even when
/// forced; over the byte limit is too large unless forced.
pub(crate) fn decide_from_sizes(
    request: &FileRequest,
    old_size: Option<u64>,
    new_size: Option<u64>,
) -> Option<DiffOutcome> {
    if request.counts == LineCounts::Binary {
        return Some(DiffOutcome::Binary { old_size, new_size });
    }
    let engine_max = MAX_SIDE_BYTES as u64;
    let beyond_engine = old_size.unwrap_or(0) > engine_max || new_size.unwrap_or(0) > engine_max;
    let over_limit = !request.force
        && matches!(
            SizeLimit::default().check_sizes(old_size.unwrap_or(0), new_size.unwrap_or(0)),
            SizeCheck::TooLarge(_)
        );
    (beyond_engine || over_limit).then_some(DiffOutcome::TooLarge {
        old_size,
        new_size,
        lines: None,
        forcible: !beyond_engine,
    })
}

/// The most lines of both sides together that "Load anyway" computes: past it the answer is
/// [`DiffOutcome::TooLarge`] with `forcible: false`. Above 100,000 lines a side the engine uses
/// Myers, whose time grows with the length of the edit script: just below this bound (249,999
/// lines a side) the worst input measured (`measure_forced_bound` in `tests/diff_bench.rs`: both
/// sides drawn at random from 16 lines) took 1.17 s in release on an Apple Silicon Mac, the other
/// hard inputs 12 to 157 ms; the same input takes 9 s at 1,000,000 lines a side, and a running
/// compute cannot be interrupted.
pub const MAX_FORCED_LINES: u64 = 500_000;

/// The answer from the line count of both sides, read: `None` when the diff is to be computed.
/// Past [`MAX_FORCED_LINES`] never computed; past the default line limit only when forced.
pub(crate) fn decide_from_lines(
    request: &FileRequest,
    old_size: Option<u64>,
    new_size: Option<u64>,
    lines: u64,
) -> Option<DiffOutcome> {
    let beyond_bound = lines > MAX_FORCED_LINES;
    let over_limit =
        !request.force && SizeLimit::default().check_lines(lines, 0) != SizeCheck::Fits;
    (beyond_bound || over_limit).then_some(DiffOutcome::TooLarge {
        old_size,
        new_size,
        lines: Some(lines),
        forcible: !beyond_bound,
    })
}

/// The answers that need no `git` at all: a submodule entry, and the same blob on both sides.
pub(super) fn answer_without_git(request: &FileRequest) -> Option<DiffOutcome> {
    if request.old_mode == MODE_SUBMODULE
        || request.new_mode == MODE_SUBMODULE
        || request.counts == LineCounts::Submodule
    {
        return Some(DiffOutcome::Submodule {
            old: request.old_blob,
            new: request.new_blob,
        });
    }
    match sides(request) {
        (Some(old), Some(new)) if old == new => {
            Some(DiffOutcome::Unchanged(UnchangedReason::SameBlob))
        }
        _ => None,
    }
}

/// The blobs to read. An added file has no old side and a deleted file no new side, whatever the
/// ids say: the all-zero id is never asked for.
pub(super) fn sides(request: &FileRequest) -> (Option<ObjectId>, Option<ObjectId>) {
    let real =
        |id: Option<ObjectId>, mode: u32| id.filter(|id| mode != 0 && id.as_bytes() != &[0; 20]);
    let old = match request.status {
        ChangeStatus::Added => None,
        _ => real(request.old_blob, request.old_mode),
    };
    let new = match request.status {
        ChangeStatus::Deleted => None,
        _ => real(request.new_blob, request.new_mode),
    };
    (old, new)
}

/// The two contents of a text diff, read and within the limits: what the compute step takes.
#[derive(Debug)]
pub(crate) struct ComputeJob {
    pub(super) old: Option<Vec<u8>>,
    pub(super) new: Option<Vec<u8>>,
    pub(super) ignore_whitespace: bool,
    /// Records the thread that frees the job (tests only): it is held, never read.
    #[cfg(test)]
    #[allow(dead_code)]
    pub(super) probe: Option<super::DropProbe>,
}

impl ComputeJob {
    /// A job for two contents already read and within the limits.
    pub(crate) fn new(
        old: Option<Vec<u8>>,
        new: Option<Vec<u8>>,
        ignore_whitespace: bool,
    ) -> ComputeJob {
        ComputeJob {
            old,
            new,
            ignore_whitespace,
            #[cfg(test)]
            probe: None,
        }
    }
}

/// What loading a file ended with.
#[derive(Debug)]
pub(super) enum Loaded {
    /// The answer, without a diff to compute.
    Done(DiffOutcome),
    /// Both contents are read: compute the diff.
    Compute(ComputeJob),
}

/// Loads a file through `reader`, cheapest step first (see [`decide_from_sizes`]): the sizes from
/// the object headers, then the contents. `current` is asked between the steps: `None` when it
/// says no or a read was cancelled (nothing is to be sent).
pub(super) fn load(
    reader: &mut ObjectReader,
    request: &FileRequest,
    begin: &dyn Fn(u64) -> Option<CancelTicket>,
) -> Option<Loaded> {
    match load_inner(reader, request, begin) {
        Ok(loaded) => loaded,
        Err(Error::Cancelled { .. }) => None,
        Err(error) => Some(Loaded::Done(DiffOutcome::Failed(error))),
    }
}

fn load_inner(
    reader: &mut ObjectReader,
    request: &FileRequest,
    begin: &dyn Fn(u64) -> Option<CancelTicket>,
) -> Result<Option<Loaded>> {
    let (old, new) = sides(request);
    let mut sizes = [None, None];
    for (slot, id) in sizes.iter_mut().zip([old, new]) {
        let Some(id) = id else { continue };
        let Some(ticket) = begin(0) else {
            return Ok(None);
        };
        reader.set_ticket(ticket);
        let Some(info) = reader.info(id)? else {
            return Ok(Some(Loaded::Done(DiffOutcome::Missing)));
        };
        if info.kind != ObjectKind::Blob {
            return Err(not_a_blob(id, info.kind));
        }
        *slot = Some(info.size);
    }
    let [old_size, new_size] = sizes;
    if let Some(outcome) = decide_from_sizes(request, old_size, new_size) {
        return Ok(Some(Loaded::Done(outcome)));
    }
    let sniff = request.counts == LineCounts::Pending;
    let mut contents = [None, None];
    for (slot, (id, size)) in contents.iter_mut().zip([(old, old_size), (new, new_size)]) {
        let (Some(id), Some(size)) = (id, size) else {
            continue;
        };
        let Some(ticket) = begin(size) else {
            return Ok(None);
        };
        reader.set_ticket(ticket);
        match read_side(reader, id, size, sniff)? {
            Side::Missing => return Ok(Some(Loaded::Done(DiffOutcome::Missing))),
            Side::Binary => {
                return Ok(Some(Loaded::Done(DiffOutcome::Binary {
                    old_size,
                    new_size,
                })));
            }
            Side::Data(data) => *slot = Some(data),
        }
    }
    let [old_data, new_data] = contents;
    // Counted even when forced (a pass at memory speed), for the bound of "Load anyway".
    let lines =
        old_data.as_deref().map_or(0, count_lines) + new_data.as_deref().map_or(0, count_lines);
    if let Some(outcome) = decide_from_lines(request, old_size, new_size, lines) {
        return Ok(Some(Loaded::Done(outcome)));
    }
    Ok(Some(Loaded::Compute(ComputeJob {
        old: old_data,
        new: new_data,
        ignore_whitespace: request.ignore_whitespace,
        #[cfg(test)]
        probe: None,
    })))
}

fn not_a_blob(id: ObjectId, kind: ObjectKind) -> Error {
    Error::malformed_output(
        COMMAND,
        format!("{} is a {kind}, not a blob", id.short_hex(7)),
    )
}

/// One side read.
pub(crate) enum Side {
    Missing,
    Binary,
    Data(Vec<u8>),
}

/// Reads one blob of `size` bytes; with `sniff`, its first [`BINARY_SNIFF_LEN`] bytes are looked
/// at first and a binary blob is not read further.
pub(crate) fn read_side(
    reader: &mut ObjectReader,
    id: ObjectId,
    size: u64,
    sniff: bool,
) -> Result<Side> {
    let Some(mut stream) = reader.open(id)? else {
        return Ok(Side::Missing);
    };
    if stream.kind() != ObjectKind::Blob {
        return Err(not_a_blob(id, stream.kind()));
    }
    if stream.size() != size {
        // The limits were decided on the checked size: content of another size is not trusted.
        return Err(Error::malformed_output(
            COMMAND,
            format!(
                "{} has {} bytes, but {size} were reported before",
                id.short_hex(7),
                stream.size()
            ),
        ));
    }
    let mut data = Vec::new();
    data.try_reserve_exact(size as usize).map_err(|_| {
        Error::git_io(
            COMMAND,
            &io::Error::new(
                io::ErrorKind::OutOfMemory,
                "the file does not fit in memory",
            ),
        )
    })?;
    if sniff {
        (&mut stream)
            .take(BINARY_SNIFF_LEN as u64)
            .read_to_end(&mut data)
            .map_err(engine_error)?;
        if is_binary(&data) {
            return Ok(Side::Binary);
        }
    }
    stream.read_to_end(&mut data).map_err(engine_error)?;
    Ok(Side::Data(data))
}

/// The engine's [`Error`] inside an I/O error of an object stream, or a plain I/O error as one.
fn engine_error(e: io::Error) -> Error {
    match e.get_ref().and_then(|i| i.downcast_ref::<Error>()) {
        Some(error) => error.clone(),
        None => Error::git_io(COMMAND, &e),
    }
}

/// The whole diff of a two-blob request on the calling thread, without the worker's threads:
/// what [`DetailsWorker::request_file`](super::DetailsWorker::request_file) answers. A cancel
/// through the reader's canceller gives [`DiffOutcome::Failed`] with [`Error::Cancelled`].
pub(crate) fn diff_blobs(reader: &mut ObjectReader, request: &FileRequest) -> DiffOutcome {
    if let Some(outcome) = answer_without_git(request) {
        return outcome;
    }
    let canceller = reader.canceller();
    match load(reader, request, &|_| Some(canceller.ticket())) {
        None => DiffOutcome::Failed(Error::cancelled(COMMAND)),
        Some(Loaded::Done(outcome)) => outcome,
        Some(Loaded::Compute(job)) => compute(job),
    }
}

/// Computes the diff of a loaded file. Runs on the compute thread.
pub(crate) fn compute(job: ComputeJob) -> DiffOutcome {
    let ComputeJob {
        old,
        new,
        ignore_whitespace,
        ..
    } = job;
    let options = DiffOptions {
        ignore_whitespace,
        ..DiffOptions::default()
    };
    let diff = match FileDiff::compute(old.as_deref(), new.as_deref(), options) {
        Ok(diff) => diff,
        Err(_) => {
            // Ruled out by the size check before the read; kept as an answer, not a panic.
            let size = |side: &Option<Vec<u8>>| side.as_ref().map(|d| d.len() as u64);
            return DiffOutcome::TooLarge {
                old_size: size(&old),
                new_size: size(&new),
                lines: None,
                forcible: false,
            };
        }
    };
    if ignore_whitespace && diff.is_unchanged() && old != new {
        return DiffOutcome::Unchanged(UnchangedReason::Whitespace);
    }
    DiffOutcome::Text(Box::new(TextDiff {
        diff,
        old: old.unwrap_or_default(),
        new: new.unwrap_or_default(),
    }))
}

/// The MD5 of a blob, streamed: one chunk in memory at a time. `None` when cancelled.
pub(super) fn md5(reader: &mut ObjectReader, blob: ObjectId) -> Option<Result<Option<Md5Digest>>> {
    let result = match reader.open(blob) {
        Ok(None) => Ok(None),
        Ok(Some(stream)) if stream.kind() != ObjectKind::Blob => {
            Err(not_a_blob(blob, stream.kind()))
        }
        Ok(Some(stream)) => md5_of_reader(stream).map(Some).map_err(engine_error),
        Err(error) => Err(error),
    };
    match result {
        Err(Error::Cancelled { .. }) => None,
        other => Some(other),
    }
}

/// The file thread: serves file and MD5 requests through a reader of its own until shutdown.
pub(super) fn serve_files(shared: Arc<Shared>, source: Arc<RepoSource>, sink: SharedFileSink) {
    let mut worker = FileWorker {
        shared,
        source,
        reader: None,
        sink,
        alive: true,
        compute_started: false,
    };
    while worker.alive {
        let step = {
            let mut inbox = worker.shared.lock();
            loop {
                // A loaded file a supersede dropped: freed here, outside the lock.
                if let Some(job) = inbox.discard.take() {
                    break Step::Free(job);
                }
                if inbox.shutdown {
                    break Step::Exit;
                }
                if std::mem::take(&mut inbox.close_file_reader) {
                    inbox.file_cancel = None;
                    break Step::Close;
                }
                if let Some((generation, job)) = inbox.take_file_job() {
                    break Step::Job(generation, job);
                }
                inbox = worker
                    .shared
                    .file_wake
                    .wait(inbox)
                    .unwrap_or_else(|e| e.into_inner());
            }
        };
        let (generation, job) = match step {
            Step::Free(job) => {
                drop(job);
                continue;
            }
            Step::Exit => break,
            Step::Close => {
                // Closes both `cat-file` processes; the next file request starts them again.
                worker.reader = None;
                continue;
            }
            Step::Job(generation, job) => (generation, job),
        };
        let ran = panic::catch_unwind(AssertUnwindSafe(|| worker.run(generation, job)));
        if ran.is_err() {
            // As on the details thread: the job answers nothing, the reader starts afresh.
            worker.shared.lock().file_cancel = None;
            worker.reader = None;
        }
    }
    let left = worker.shared.lock().discard.take();
    drop(left);
    let FileWorker { reader, sink, .. } = worker;
    drop(reader);
    drop(sink);
}

/// What the file thread does next.
enum Step {
    Free(ComputeJob),
    Exit,
    Close,
    Job(Generation, FileJob),
}

/// The compute thread: computes the waiting diff, one at a time, newest first, and sends it if
/// it is still current. Owns no reader. Ends at shutdown once the compute running returns.
fn serve_computes(shared: Arc<Shared>, sink: SharedFileSink) {
    loop {
        let next = {
            let mut inbox = shared.lock();
            loop {
                if inbox.shutdown {
                    break None;
                }
                if let Some(next) = inbox.compute_pending.take() {
                    break Some(next);
                }
                inbox = shared
                    .compute_wake
                    .wait(inbox)
                    .unwrap_or_else(|e| e.into_inner());
            }
        };
        // Current when taken: a newer request empties the slot under the lock.
        let Some((generation, job)) = next else {
            break;
        };
        // A stale result is dropped on arrival by `send_file`, which frees it.
        let computed = panic::catch_unwind(AssertUnwindSafe(|| {
            #[cfg(test)]
            shared.hooks.before_compute();
            compute(job)
        }));
        if let Ok(outcome) = computed {
            if !shared.send_file(&sink, generation, FileReply::Diff(outcome)) {
                break;
            }
        }
    }
    // From now on the file thread answers diffs itself; a file it put here meanwhile is freed.
    let left = {
        let mut inbox = shared.lock();
        inbox.compute_ended = true;
        inbox.compute_pending.take()
    };
    drop(left);
}

struct FileWorker {
    shared: Arc<Shared>,
    source: Arc<RepoSource>,
    reader: Option<ObjectReader>,
    sink: SharedFileSink,
    /// False once the sink refused an event.
    alive: bool,
    /// The compute thread has been started.
    compute_started: bool,
}

impl FileWorker {
    fn run(&mut self, generation: Generation, job: FileJob) {
        if !self.shared.is_file_current(generation) {
            return;
        }
        match job {
            FileJob::Diff(request) => self.diff(generation, &request),
            FileJob::Md5(blob) => self.md5(generation, blob),
        }
    }

    fn send(&mut self, generation: Generation, reply: FileReply) {
        if !self.shared.send_file(&self.sink, generation, reply) {
            self.alive = false;
        }
    }

    /// The reader of this thread, started once the repository opens.
    fn reader(&mut self) -> Result<&mut ObjectReader> {
        if self.reader.is_none() {
            let repo = self.source.get()?;
            let reader = ObjectReader::new(&repo);
            // A drop meanwhile is seen by the check before each read (`begin_file_read`).
            self.shared.lock().file_cancel = Some(reader.canceller());
            self.reader = Some(reader);
        }
        match self.reader.as_mut() {
            Some(reader) => Ok(reader),
            None => Err(Error::cancelled(OPEN_COMMAND)),
        }
    }

    fn diff(&mut self, generation: Generation, request: &FileRequest) {
        if let Some(outcome) = answer_without_git(request) {
            self.send(generation, FileReply::Diff(outcome));
            return;
        }
        let shared = Arc::clone(&self.shared);
        let loaded = match self.reader() {
            Ok(reader) => load(reader, request, &|size| {
                let ticket = shared.begin_file_read(generation, size);
                #[cfg(test)]
                shared.hooks.after_begin_read();
                ticket
            }),
            Err(Error::Cancelled { .. }) => None,
            Err(error) => Some(Loaded::Done(DiffOutcome::Failed(error))),
        };
        self.shared.end_file_read();
        match loaded {
            None => {}
            Some(Loaded::Done(outcome)) => self.send(generation, FileReply::Diff(outcome)),
            Some(Loaded::Compute(job)) => {
                #[cfg(test)]
                let job = ComputeJob {
                    probe: Some(self.shared.hooks.probe()),
                    ..job
                };
                self.hand_to_compute(generation, job)
            }
        }
    }

    /// Puts a loaded file of the current request in the compute slot (empty then: a newer request
    /// moved anything there to be freed), starting the compute thread first if it is not running
    /// yet. If the thread cannot start, or has ended, the diff is answered `Failed` and the file
    /// is freed: nothing is left waiting for a thread that will never take it.
    fn hand_to_compute(&mut self, generation: Generation, job: ComputeJob) {
        #[cfg(test)]
        self.shared.hooks.at_handoff();
        if !self.compute_started {
            if let Err(error) = self.start_compute() {
                drop(job);
                let error = Error::git_io(COMPUTE_THREAD, &error);
                self.send(generation, FileReply::Diff(DiffOutcome::Failed(error)));
                return;
            }
            self.compute_started = true;
        }
        let mut inbox = self.shared.lock();
        if inbox.file_latest != generation || inbox.shutdown {
            drop(inbox);
            drop(job); // stale: freed here, outside the lock
            return;
        }
        if inbox.compute_ended {
            drop(inbox);
            drop(job);
            let error = Error::git_io(COMPUTE_THREAD, &io::Error::other("the thread has ended"));
            self.send(generation, FileReply::Diff(DiffOutcome::Failed(error)));
            return;
        }
        // Every supersede empties the slot, and one current request loads one file: the slot is
        // empty here.
        debug_assert!(inbox.compute_pending.is_none());
        inbox.compute_pending = Some((generation, job));
        drop(inbox);
        self.shared.compute_wake.notify_one();
    }

    /// Starts the compute thread.
    fn start_compute(&self) -> io::Result<()> {
        #[cfg(test)]
        if self.shared.hooks.compute_spawn_fails() {
            return Err(io::Error::other("refused by the test"));
        }
        let (shared, sink) = (Arc::clone(&self.shared), Arc::clone(&self.sink));
        std::thread::Builder::new()
            .name(COMPUTE_THREAD.into())
            .spawn(move || serve_computes(shared, sink))
            .map(|_| ())
    }

    fn md5(&mut self, generation: Generation, blob: ObjectId) {
        let shared = Arc::clone(&self.shared);
        let digest = match self.reader() {
            // An MD5 is asked for a binary file, once a side: it counts as large, so a newer
            // request stops it at once instead of letting it stream to the end for nothing.
            Ok(reader) => match shared.begin_file_read(generation, u64::MAX) {
                Some(ticket) => {
                    #[cfg(test)]
                    shared.hooks.after_begin_read();
                    reader.set_ticket(ticket);
                    md5(reader, blob)
                }
                None => None,
            },
            Err(Error::Cancelled { .. }) => None,
            Err(error) => Some(Err(error)),
        };
        self.shared.end_file_read();
        if let Some(digest) = digest {
            self.send(generation, FileReply::Md5 { blob, digest });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::{DEFAULT_MAX_BYTES, MAX_SIDE_BYTES};

    fn request(counts: LineCounts, force: bool) -> FileRequest {
        FileRequest {
            commit: ObjectId::from_bytes([1; 20]),
            path: b"f".as_slice().into(),
            status: ChangeStatus::Modified,
            old_blob: Some(ObjectId::from_bytes([2; 20])),
            new_blob: Some(ObjectId::from_bytes([3; 20])),
            old_mode: 0o100644,
            new_mode: 0o100644,
            counts,
            ignore_whitespace: false,
            force,
        }
    }

    const TEXT: LineCounts = LineCounts::Text {
        added: 1,
        removed: 1,
    };

    #[test]
    fn an_added_file_has_no_old_side_whatever_its_old_id_and_mode() {
        let added = FileRequest {
            status: ChangeStatus::Added,
            ..request(TEXT, false)
        };
        assert_eq!(sides(&added), (None, added.new_blob));
    }

    #[test]
    fn a_deleted_file_has_no_new_side_whatever_its_new_id_and_mode() {
        let deleted = FileRequest {
            status: ChangeStatus::Deleted,
            ..request(TEXT, false)
        };
        assert_eq!(sides(&deleted), (deleted.old_blob, None));
    }

    #[test]
    fn the_all_zero_id_is_no_side_whatever_the_status_and_mode() {
        let zero = ObjectId::from_bytes([0; 20]);
        let odd = FileRequest {
            old_blob: Some(zero),
            new_blob: Some(zero),
            ..request(TEXT, false)
        };
        assert_eq!(sides(&odd), (None, None));
    }

    #[test]
    fn a_mode_of_zero_is_no_side_whatever_the_status_and_id() {
        let odd = FileRequest {
            old_mode: 0,
            new_mode: 0,
            ..request(TEXT, false)
        };
        assert_eq!(sides(&odd), (None, None));
    }

    #[test]
    fn within_the_byte_limit_the_contents_are_read() {
        let half = DEFAULT_MAX_BYTES / 2;
        assert!(decide_from_sizes(&request(TEXT, false), Some(half), Some(half)).is_none());
        assert!(decide_from_sizes(&request(LineCounts::Pending, false), None, Some(10)).is_none());
    }

    #[test]
    fn over_the_byte_limit_is_too_large_unless_forced() {
        let half = DEFAULT_MAX_BYTES / 2;
        let outcome = decide_from_sizes(&request(TEXT, false), Some(half), Some(half + 1));
        assert!(
            matches!(
                outcome,
                Some(DiffOutcome::TooLarge {
                    old_size: Some(o),
                    new_size: Some(n),
                    lines: None,
                    forcible: true,
                }) if o == half && n == half + 1
            ),
            "{outcome:?}"
        );
        assert!(decide_from_sizes(&request(TEXT, true), Some(half), Some(half + 1)).is_none());
    }

    #[test]
    fn a_binary_hint_answers_from_the_sizes_even_over_the_limit_and_when_forced() {
        for force in [false, true] {
            let outcome = decide_from_sizes(
                &request(LineCounts::Binary, force),
                None,
                Some(50 * 1024 * 1024),
            );
            assert!(
                matches!(
                    outcome,
                    Some(DiffOutcome::Binary {
                        old_size: None,
                        new_size: Some(n)
                    }) if n == 50 * 1024 * 1024
                ),
                "{outcome:?}"
            );
        }
    }

    fn forcible(outcome: Option<DiffOutcome>) -> Option<bool> {
        match outcome {
            None => None,
            Some(DiffOutcome::TooLarge {
                forcible,
                lines: Some(_),
                ..
            }) => Some(forcible),
            Some(other) => panic!("{other:?}"),
        }
    }

    #[test]
    fn over_the_line_limit_is_too_large_unless_forced() {
        let over = SizeLimit::default().max_lines + 1;
        let decide = |force| forcible(decide_from_lines(&request(TEXT, force), None, None, over));
        assert_eq!(decide(false), Some(true));
        assert_eq!(decide(true), None);
    }

    #[test]
    fn over_the_forced_line_bound_is_too_large_even_when_forced() {
        for force in [false, true] {
            let decide =
                |lines| forcible(decide_from_lines(&request(TEXT, force), None, None, lines));
            assert_eq!(decide(MAX_FORCED_LINES + 1), Some(false), "force {force}");
            let at = decide(MAX_FORCED_LINES);
            assert_eq!(at, (!force).then_some(true), "force {force}");
        }
    }

    #[test]
    fn a_side_the_engine_cannot_hold_is_too_large_even_when_forced() {
        let huge = MAX_SIDE_BYTES as u64 + 1;
        let outcome = decide_from_sizes(&request(TEXT, true), Some(1), Some(huge));
        assert!(
            matches!(
                outcome,
                Some(DiffOutcome::TooLarge {
                    forcible: false,
                    ..
                })
            ),
            "{outcome:?}"
        );
    }
}
