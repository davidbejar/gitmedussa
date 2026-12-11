//! The started blame run: reading it, and stopping it.

use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::git::{BlameTarget, ConversionConfig, GitCancel, GitStream, Repository, Run};
use crate::oid::ObjectId;

use super::file::{check_on_disk, refusal_text};
use super::{BlameBatch, BlameFile, BlameModel, IncrementalParser};

/// `error`, unless the run was cancelled: a cancel wins over any failure that comes with it
/// (Git killed by the cancel, or the output cut short by it).
fn or_cancelled(cancelled: bool, label: String, error: Error) -> Error {
    if cancelled {
        Error::cancelled(label)
    } else {
        error
    }
}

fn refused(why: &BlameFile) -> Error {
    Error::git_io(
        "git blame",
        &io::Error::new(io::ErrorKind::InvalidInput, refusal_text(why)),
    )
}

/// The size of one read from `git`.
const READ_BLOCK: usize = 64 * 1024;

/// What to blame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlameSource {
    /// The file as it is in this commit.
    Commit(ObjectId),
    /// The file on disk against `HEAD` (see the module documentation).
    WorkTree,
}

/// The two switches of the blame view, both off by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlameOptions {
    /// "Detect moved lines": `-M`.
    pub moved: bool,
    /// "Detect copied lines": `-C`.
    pub copied: bool,
}

/// Stops a [`BlameRun`] from any thread. Cheap to clone; `Send` and `Sync`.
#[derive(Clone, Debug)]
pub struct BlameCancel {
    cancelled: Arc<AtomicBool>,
    git: GitCancel,
}

impl BlameCancel {
    /// Kills `git` and everything it started. [`BlameRun::read`] then returns
    /// [`Error::Cancelled`](crate::Error). Returns at once; after the run has ended it changes
    /// nothing.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.git.cancel();
    }
}

/// A started `git blame --incremental` run. Dropping it kills `git`.
#[derive(Debug)]
pub struct BlameRun {
    stream: GitStream,
    parser: IncrementalParser,
    cancel: BlameCancel,
}

impl BlameRun {
    /// Starts blaming the file `path` (as Git names it, relative to the top of the work tree,
    /// bytes as they are, `/` between parts). Blocks for a moment (a work tree's start reads the
    /// config): call it off the UI thread.
    ///
    /// Errors: a path that is not one file name, or a repository whose work tree may not be
    /// read for [`BlameSource::WorkTree`] (`GitIo`, `InvalidInput`), Git that cannot be run.
    /// Git's own refusals (a path that is not in the commit, an unborn `HEAD`) come out of
    /// [`BlameRun::read`] as [`Error::GitFailed`](crate::Error) with Git's message.
    pub fn start(
        repo: &Repository,
        source: BlameSource,
        path: &[u8],
        options: BlameOptions,
    ) -> Result<BlameRun> {
        let (moved, copied) = (options.moved, options.copied);
        let stream = match source {
            BlameSource::Commit(commit) => repo.stream(Run::Blame {
                target: BlameTarget::Commit(commit),
                path,
                moved,
                copied,
            })?,
            BlameSource::WorkTree => {
                if repo.readable_work_tree().is_none() {
                    return Err(refused(&BlameFile::NoWorkTree));
                }
                let config = ConversionConfig::read(repo)?;
                // The same checks as `blame_file_on_disk`: Git, given a path, would read through
                // a link to another folder, and would run a filter the checks refuse.
                if let Err(refusal) = check_on_disk(repo, &config, path)? {
                    return Err(refused(&refusal));
                }
                repo.stream(Run::Blame {
                    target: BlameTarget::WorkTree { config: &config },
                    path,
                    moved,
                    copied,
                })?
            }
        };
        let cancel = BlameCancel {
            cancelled: Arc::new(AtomicBool::new(false)),
            git: stream.canceller(),
        };
        Ok(BlameRun {
            stream,
            parser: IncrementalParser::new(),
            cancel,
        })
    }

    /// A handle that stops this run from another thread.
    pub fn canceller(&self) -> BlameCancel {
        self.cancel.clone()
    }

    /// Reads the run to its end on the calling thread. `on_batch` gets each batch as soon as the
    /// bytes that complete it have arrived (one per read of up to 64 KiB, and none that is
    /// empty). Errors: [`Error::Cancelled`](crate::Error) after [`BlameCancel::cancel`];
    /// `GitFailed` when Git fails (with its stderr excerpt); `MalformedOutput` when the output
    /// cannot be read. A cancel wins over a failure. Output that ends in a way that cannot be
    /// read is the error of a failing Git when Git failed; output that cannot be read while Git
    /// still runs ends the run (Git is killed) with `MalformedOutput`.
    pub fn read(self, mut on_batch: impl FnMut(BlameBatch)) -> Result<()> {
        let BlameRun {
            mut stream,
            mut parser,
            cancel,
        } = self;
        let label = stream.label().to_string();
        let cancelled = || cancel.cancelled.load(Ordering::SeqCst);
        let mut block = vec![0u8; READ_BLOCK];
        loop {
            if cancelled() {
                return Err(Error::cancelled(label));
            }
            match stream.read(&mut block) {
                Ok(0) => break,
                Ok(n) => {
                    let mut batch = BlameBatch::default();
                    if let Err(e) = parser.feed(&block[..n], &mut batch) {
                        // Git, still running, is killed with the stream: waiting for it to
                        // finish could take as long as the file.
                        drop(stream);
                        return Err(or_cancelled(cancelled(), label, e));
                    }
                    if !batch.is_empty() {
                        on_batch(batch);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => {
                    let error = Error::git_io(label.clone(), &e);
                    return Err(or_cancelled(cancelled(), label, error));
                }
            }
        }
        let finished = stream.finish();
        if cancelled() {
            return Err(Error::cancelled(label));
        }
        finished?;
        parser.finish()
    }

    /// [`BlameRun::read`] into `model`, which the batches are applied to as they arrive. After a
    /// run that ended well the model must be complete: lines left unattributed mean the file is
    /// not the one that was blamed (it changed on disk), reported as `MalformedOutput`. A batch
    /// that does not fit the model stops the run and is the error.
    pub fn read_into(self, model: &mut BlameModel) -> Result<()> {
        let cancel = self.canceller();
        let mut refused = None;
        let result = self.read(|batch| {
            if refused.is_none() {
                if let Err(e) = model.apply(batch) {
                    refused = Some(e);
                    cancel.cancel();
                }
            }
        });
        if let Some(e) = refused {
            return Err(e);
        }
        result?;
        if !model.is_complete() {
            return Err(Error::malformed_output(
                "git blame",
                format!(
                    "blame covers {} of the {} lines of the file: it is not the file that was read",
                    model.attributed_lines(),
                    model.line_count()
                ),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancel_wins_over_every_failure_that_comes_with_it() {
        let failures = || {
            [
                Error::malformed_output("git blame", "garbage"),
                Error::git_io("git blame", &io::Error::other("broken pipe")),
            ]
        };
        for error in failures() {
            let kept = or_cancelled(false, "git blame".into(), error);
            assert!(!matches!(kept, Error::Cancelled { .. }), "{kept:?}");
        }
        for error in failures() {
            let kept = or_cancelled(true, "git blame".into(), error);
            assert!(matches!(kept, Error::Cancelled { .. }), "{kept:?}");
        }
    }
}
