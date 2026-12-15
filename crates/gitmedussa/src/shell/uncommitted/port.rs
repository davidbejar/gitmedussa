//! What the uncommitted-changes panel and its diffs ask of Git: the typed reads of
//! `gitmedussa-core`, behind a trait so that tests can answer by hand.
//!
//! Every method blocks, so the callers run them on a background thread. The real port opens the
//! repository on first use (on that thread), and nothing here runs a `git` command of its own:
//! only [`read_status`], [`untracked_files`], [`work_tree_diff`], [`stash_files`], [`read_refs`],
//! [`read_stash_record`] and [`ignored_folders`] are called.

use crate::history::Stop;
use gitmedussa_core::{
    ignored_folders, read_refs, read_stash_record, read_status, stash_files, untracked_files,
    work_tree_diff, DiffOutcome, Error, Git, GitRef, ObjectId, ObjectReader, Repository, Result,
    RunOrigin, Stash, StashFiles, UntrackedFolder, WorkTreeDiff, WorkTreeFileRequest,
    WorkTreeStatus,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// The reads of the work tree of one repository.
pub trait WorkTreePort: Send + Sync {
    /// The repository this port has opened, if it has: never opens one. The co-author reader
    /// borrows it (its `git` is already checked); a port that opens nothing gives `None`.
    fn opened_repository(&self) -> Option<Repository> {
        None
    }
    /// [`read_status`], with Git's runs started by `origin`.
    fn read_status(&self, origin: RunOrigin) -> Result<Option<WorkTreeStatus>>;
    /// [`untracked_files`]: the files of one untracked folder, at most `limit`, with Git's runs
    /// started by `origin`.
    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: RunOrigin,
    ) -> Result<Option<UntrackedFolder>>;
    /// [`work_tree_diff`] of one file, with Git's runs started by `origin`.
    fn diff(&self, request: &WorkTreeFileRequest, origin: RunOrigin) -> WorkTreeDiff;
    /// [`WorkTreePort::diff`] that `stop` can end: the object reader of the diff is killed when
    /// `stop` is called (see [`crate::history::Stop`]), so a read that waits on Git returns at
    /// once with [`DiffOutcome::Failed`] holding [`gitmedussa_core::Error::Cancelled`]. A port
    /// that cannot be stopped answers as `diff` does.
    fn diff_stoppable(
        &self,
        request: &WorkTreeFileRequest,
        origin: RunOrigin,
        stop: &Stop,
    ) -> WorkTreeDiff {
        let _ = stop;
        self.diff(request, origin)
    }
    /// [`stash_files`]: what one stash holds. The stash details panel reads it through the same
    /// port as the uncommitted state, because both are reads of one repository that run in the
    /// background; a port that does not read stashes says so.
    fn stash_files(&self, _stash: &Stash) -> Result<StashFiles> {
        Err(gitmedussa_core::Error::malformed_output(
            "git diff-tree",
            "this port does not read stashes",
        ))
    }

    /// [`read_stash_record`]: the stash record as the history load reads it, for the same
    /// catch-up, with Git's runs (in a reftable repository) started by `origin`. A port that does
    /// not read it says so, and the refresh compares the history.
    fn read_stash_record(&self, _origin: RunOrigin) -> Result<Vec<(ObjectId, usize)>> {
        Err(gitmedussa_core::Error::malformed_output(
            "logs/refs/stash",
            "this port does not read the stash record",
        ))
    }

    /// [`read_refs`]: the refs alone, for a refresh that compares the history only when they
    /// moved, with Git's runs started by `origin`. A port that does not read refs says so, and
    /// the refresh compares the history.
    fn read_refs(&self, _origin: RunOrigin) -> Result<Vec<GitRef>> {
        Err(gitmedussa_core::Error::malformed_output(
            "git for-each-ref",
            "this port does not read refs",
        ))
    }

    /// [`ignored_folders`]: the folders Git ignores as a
    /// whole, relative to the work tree, for the watcher's list; `None` when there is no work
    /// tree. Git's runs are started by `origin`. A port that does not read them says so, and
    /// the watcher is left with no list (it hears everything).
    fn ignored_folders(&self, _origin: RunOrigin) -> Result<Option<Vec<PathBuf>>> {
        Err(gitmedussa_core::Error::malformed_output(
            "git status",
            "this port does not read ignored folders",
        ))
    }
}

/// How the port of a folder is made. The application uses [`real_work_tree`]; tests inject one.
pub type StartWorkTree = Rc<dyn Fn(&Path) -> Arc<dyn WorkTreePort>>;

/// The port that reads the repository with the installed `git`.
pub fn real_work_tree() -> StartWorkTree {
    Rc::new(|folder| Arc::new(RealWorkTree::new(folder)))
}

/// The port of the real application. The repository is opened by the first call, which runs on a
/// background thread; a failed open is tried again by the next call.
pub struct RealWorkTree {
    folder: PathBuf,
    /// The `git` to run; `None` finds it as the application does.
    program: Option<PathBuf>,
    repository: Mutex<Option<Repository>>,
}

impl RealWorkTree {
    /// A port for the repository at `folder`. Opens nothing yet.
    pub fn new(folder: &Path) -> RealWorkTree {
        RealWorkTree::with_program(folder, None)
    }

    /// A port for the repository at `folder` that runs the `git` at `program` (`None`: the one the
    /// application finds). For tests that put a stand-in in its place.
    pub fn with_program(folder: &Path, program: Option<PathBuf>) -> RealWorkTree {
        RealWorkTree {
            folder: folder.to_path_buf(),
            program,
            repository: Mutex::new(None),
        }
    }

    fn repository(&self) -> Result<Repository> {
        let mut slot = self.repository.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(repository) = &*slot {
            return Ok(repository.clone());
        }
        let opened = Git::start(self.program.as_deref())?.open(&self.folder)?;
        *slot = Some(opened.clone());
        Ok(opened)
    }
}

impl WorkTreePort for RealWorkTree {
    fn opened_repository(&self) -> Option<Repository> {
        self.repository
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn read_status(&self, origin: RunOrigin) -> Result<Option<WorkTreeStatus>> {
        read_status(&self.repository()?.with_origin(origin))
    }

    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        untracked_files(&self.repository()?.with_origin(origin), folder, limit)
    }

    fn diff(&self, request: &WorkTreeFileRequest, origin: RunOrigin) -> WorkTreeDiff {
        let repository = match self.repository() {
            Ok(repository) => repository.with_origin(origin),
            Err(error) => return WorkTreeDiff::Diff(DiffOutcome::Failed(error)),
        };
        let mut reader = ObjectReader::new(&repository);
        work_tree_diff(&repository, &mut reader, request)
    }

    fn diff_stoppable(
        &self,
        request: &WorkTreeFileRequest,
        origin: RunOrigin,
        stop: &Stop,
    ) -> WorkTreeDiff {
        let repository = match self.repository() {
            Ok(repository) => repository.with_origin(origin),
            Err(error) => return WorkTreeDiff::Diff(DiffOutcome::Failed(error)),
        };
        if stop.is_stopped() {
            return WorkTreeDiff::Diff(DiffOutcome::Failed(Error::cancelled(
                "read a working file",
            )));
        }
        let mut reader = ObjectReader::new(&repository);
        // A stop kills the reader's process when a request is in flight. One that comes earlier,
        // while the diff still runs `git config` and `git check-attr`, finds nothing to kill: the
        // ticket taken here makes the reader refuse the requests that follow. A stop that comes
        // after the request was written is a kill of its process.
        let canceller = reader.canceller();
        reader.set_ticket(canceller.ticket());
        stop.register(move || canceller.cancel());
        work_tree_diff(&repository, &mut reader, request)
    }

    fn stash_files(&self, stash: &Stash) -> Result<StashFiles> {
        stash_files(&self.repository()?, stash)
    }

    fn read_refs(&self, origin: RunOrigin) -> Result<Vec<GitRef>> {
        read_refs(&self.repository()?.with_origin(origin))
    }

    fn read_stash_record(&self, origin: RunOrigin) -> Result<Vec<(ObjectId, usize)>> {
        read_stash_record(&self.repository()?.with_origin(origin))
    }

    fn ignored_folders(&self, origin: RunOrigin) -> Result<Option<Vec<PathBuf>>> {
        let found = ignored_folders(&self.repository()?.with_origin(origin))?;
        Ok(found.map(|found| found.into_folders()))
    }
}
