//! The details worker: one background thread per open repository that answers "what is in this
//! commit" for the commit details panel.
//!
//! (Documentation follows with the implementation.)

use std::sync::Arc;

use crate::commit_object::CommitObject;
use crate::error::{Error, Result};
use crate::file_list::FileListing;
use crate::git::Repository;
use crate::oid::ObjectId;

/// Tells replies of different requests apart. It grows with every request; a reply whose
/// generation is not the latest one the UI asked for is stale and is dropped.
pub type Generation = u64;

/// "Details of this commit".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailsRequest {
    /// The commit.
    pub commit: ObjectId,
    /// Its first parent, which the changed files are compared with; `None` for a root commit
    /// (compared with the empty tree).
    pub first_parent: Option<ObjectId>,
}

/// One part of the answer to a request.
#[derive(Debug)]
pub enum DetailsReply {
    /// The commit object, parsed, or why it could not be read.
    Commit(Result<CommitObject>),
    /// The changed files, line counts still pending.
    Files(FileListing),
    /// The changed files with their line counts: replaces [`DetailsReply::Files`].
    FilesFinal(FileListing),
    /// The changed files could not be listed.
    FilesFailed(Error),
    /// The list was delivered, the line counts will not come.
    CountsFailed(Error),
}

/// A reply and the request it answers.
#[derive(Debug)]
pub struct DetailsEvent {
    /// The generation of the request.
    pub generation: Generation,
    /// The reply.
    pub reply: DetailsReply,
}

/// The handle of the details worker.
pub struct DetailsWorker {
    _shared: Arc<()>,
}

impl DetailsWorker {
    /// A worker that opens its repository with `open` on its own thread and sends every reply to
    /// `sink`. Starts nothing.
    pub fn new(
        open: impl FnMut() -> Result<Repository> + Send + 'static,
        sink: impl FnMut(DetailsEvent) -> bool + Send + 'static,
    ) -> DetailsWorker {
        let _ = (open, sink);
        DetailsWorker {
            _shared: Arc::new(()),
        }
    }

    /// Asks for the details of a commit.
    pub fn request(&self, request: DetailsRequest) -> Generation {
        let _ = request;
        0
    }

    /// Supersedes the current request without a new one.
    pub fn supersede(&self) -> Generation {
        0
    }

    /// The generation of the latest request.
    pub fn generation(&self) -> Generation {
        0
    }

    /// True once the thread has been started.
    pub fn is_started(&self) -> bool {
        false
    }
}
