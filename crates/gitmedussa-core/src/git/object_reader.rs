//! Reading Git objects through long-lived `git cat-file` processes.

use std::io::{self, Read};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::git::batch::{BatchProcess, FrameError, Mode};
use crate::git::object::{Header, ObjectInfo, ObjectKind};
use crate::git::stream::stderr_excerpt;
use crate::git::{GitCancel, Repository};
use crate::oid::ObjectId;

/// How much of an abandoned reply is still read and thrown away; above it the process is killed
/// instead and a fresh one starts on the next request.
///
/// Draining costs what it costs `git` to produce and us to read the bytes: a few hundred
/// microseconds per MiB for a stored blob, a few milliseconds for a well-compressed one. A fresh
/// process costs 15 to 45 ms to start (`spikes/git-cost`), more on Windows. One MiB is far below
/// the break-even on every platform measured, so a reply that is nearly done, or small, is
/// drained and the process lives on. Callers that only want to look at the start of a large
/// object should ask [`ObjectReader::info`] first and not open what they will not read.
pub const DRAIN_LIMIT: u64 = 1024 * 1024;

/// How long dropping an [`ObjectReader`] waits for its processes to leave by themselves after
/// their stdin is closed (a healthy `cat-file` takes a millisecond or two). Whatever is still
/// running then is killed. The wait is shared by both processes.
const SHUTDOWN_WAIT: Duration = Duration::from_millis(200);

/// What [`ObjectReader::read`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectRead {
    /// The repository has no such object.
    Missing,
    /// The object is larger than the cap given; none of it was read.
    TooLarge(ObjectInfo),
    /// The whole object.
    Found {
        /// What the object is.
        kind: ObjectKind,
        /// Its bytes, exactly as Git stores them.
        data: Vec<u8>,
    },
}

/// Reads Git objects (blobs, trees, commits, tags) through long-lived `git cat-file` processes:
/// about 0.01 to 0.07 ms per request instead of 15 to 45 ms for a `git` run of its own
/// (`spikes/git-cost`).
///
/// - **Two processes, both lazy.** Content comes from `git cat-file --batch`, kind and size alone
///   from `git cat-file --batch-check` ([`ObjectReader::info`]), each started by the first
///   request that needs it, not by [`ObjectReader::new`]. (`--batch-command`, which would serve
///   both from one process, exists only from Git 2.36; the floor is 2.31.) They are set up like
///   every other run (see [`GitCommand`](crate::GitCommand)): the safe options and environment,
///   no console window on Windows, their own process group (macOS) or job object (Windows) so
///   stopping one stops its children. Neither is ever given `--textconv` or `--filters`: what
///   comes back are the bytes Git stores.
/// - **Requests are typed.** Only an [`ObjectId`] can be asked for, never a revision string, so a
///   newline or an option can never reach the process and corrupt its protocol. Callers get blob
///   ids from the changed-file list.
/// - **One request at a time.** Every method takes `&mut self`, and the stream of an open
///   object borrows the reader until it is dropped, so replies cannot interleave.
/// - **Threads.** `ObjectReader` is `Send`, not `Sync`: build it anywhere, then let one
///   background thread own it and make all its requests. The only thing to call from another
///   thread is the [`ObjectCancel`] from [`ObjectReader::canceller`]. A request blocks its
///   thread until `git` answers; use the canceller to stop one that is taking too long.
/// - **Abandoned replies** never throw the stream out of step: see [`ObjectStream`]'s drop rule
///   and [`DRAIN_LIMIT`].
/// - **Failure and restart.** If a process dies, is killed, or says something that is not a
///   reply, the request in flight fails with an error that names the command (and, for a dead
///   process, its exit code and the head of its stderr), the process is killed and reaped, and
///   the next request starts a fresh one. No request waits forever on a dead process (its
///   output ends), and stderr is drained all the time so a chatty `git` never blocks. A
///   `git` that stays alive and silent can only be ended by the canceller.
/// - **Shutdown.** Dropping the reader closes both stdins, waits up to 200 ms in all for the
///   processes to leave, then kills what remains: no zombie, nothing left running.
pub struct ObjectReader {
    repo: Repository,
    batch: Option<BatchProcess>,
    check: Option<BatchProcess>,
    control: Arc<Control>,
}

/// Stops the request an [`ObjectReader`] is serving, from any thread. Cheap to clone; `Send` and
/// `Sync`. Made by [`ObjectReader::canceller`]; it works for the reader's whole life, across
/// restarts of its processes.
#[derive(Clone)]
pub struct ObjectCancel {
    control: Arc<Control>,
}

impl ObjectCancel {
    /// Stops the request in flight, if any: kills the process serving it, so a read that is
    /// blocked returns at once with [`Error::Cancelled`] (through an [`ObjectStream`], inside the
    /// `io::Error`, see [`ObjectStream`]). The next request starts a fresh process and works.
    ///
    /// It only touches a request that is in flight: from the moment its process is running and
    /// the request is about to be written until its stream is read to the end or dropped. A
    /// cancel during the start-up of a process (15 to 45 ms) is therefore lost, and one job that
    /// makes several requests in a row needs a stop flag of its own between them. With nothing in flight it does nothing, so a cancel that
    /// arrives a moment late cannot spoil the request that follows. A reply that was already
    /// complete when the cancel arrived is still delivered.
    pub fn cancel(&self) {
        self.control.cancel();
    }
}

impl std::fmt::Debug for ObjectCancel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ObjectCancel")
    }
}

/// What the cancel handles share with the reader: the process serving the request in flight.
struct Control {
    inner: Mutex<ControlInner>,
}

struct ControlInner {
    active: Option<GitCancel>,
    hit: bool,
}

impl Control {
    fn lock(&self) -> MutexGuard<'_, ControlInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn begin(&self, killer: GitCancel) {
        let mut inner = self.lock();
        inner.active = Some(killer);
        inner.hit = false;
    }

    /// Ends the request in flight; true if a cancel hit it (and so killed its process).
    fn end(&self) -> bool {
        let mut inner = self.lock();
        inner.active = None;
        std::mem::take(&mut inner.hit)
    }

    fn cancel(&self) {
        let mut inner = self.lock();
        if let Some(killer) = &inner.active {
            killer.cancel();
            inner.hit = true;
        }
    }
}

impl ObjectReader {
    /// A reader for `repo`. Starts nothing: each process starts on the first request that needs
    /// it.
    pub fn new(repo: &Repository) -> ObjectReader {
        ObjectReader {
            repo: repo.clone(),
            batch: None,
            check: None,
            control: Arc::new(Control {
                inner: Mutex::new(ControlInner {
                    active: None,
                    hit: false,
                }),
            }),
        }
    }

    /// A handle that stops the request in flight from another thread.
    pub fn canceller(&self) -> ObjectCancel {
        ObjectCancel {
            control: Arc::clone(&self.control),
        }
    }

    /// The kind and size of an object, without its content. `None` if the repository has no such
    /// object.
    pub fn info(&mut self, id: ObjectId) -> Result<Option<ObjectInfo>> {
        match self.request(Mode::Check, id)? {
            Header::Missing => Ok(None),
            Header::Found(info) => Ok(Some(info)),
        }
    }

    /// Starts reading an object: the kind and size at once, the bytes through [`Read`]. `None`
    /// if the repository has no such object.
    pub fn open(&mut self, id: ObjectId) -> Result<Option<ObjectStream<'_>>> {
        match self.request(Mode::Batch, id)? {
            Header::Missing => Ok(None),
            Header::Found(info) => Ok(Some(ObjectStream {
                reader: self,
                info,
                remaining: info.size,
                state: StreamState::Reading,
            })),
        }
    }

    /// Reads a whole object into memory, if it is at most `cap` bytes. Over the cap nothing is
    /// read into memory: the answer is [`ObjectRead::TooLarge`] with the kind and size. The
    /// reply is dropped unread, so if the object is above [`DRAIN_LIMIT`] the content process is
    /// killed and the next read pays its start-up: ask [`ObjectReader::info`] first when the
    /// size is likely to be over the cap.
    pub fn read(&mut self, id: ObjectId, cap: u64) -> Result<ObjectRead> {
        let Some(mut stream) = self.open(id)? else {
            return Ok(ObjectRead::Missing);
        };
        if stream.size() > cap {
            return Ok(ObjectRead::TooLarge(stream.info));
        }
        let kind = stream.kind();
        let data = stream.read_all()?;
        Ok(ObjectRead::Found { kind, data })
    }

    /// Sends a request on the process of `mode` (starting it if needed) and reads the header. For
    /// `Mode::Check` the request is over when this returns; for `Mode::Batch` a found object's
    /// content follows and the control stays active until it has been read.
    fn request(&mut self, mode: Mode, id: ObjectId) -> Result<Header> {
        let slot = match mode {
            Mode::Batch => &mut self.batch,
            Mode::Check => &mut self.check,
        };
        let process = match slot {
            Some(process) => process,
            None => slot.insert(BatchProcess::start(&self.repo, mode)?),
        };
        self.control.begin(process.canceller());
        let header = process
            .send(&id)
            .map_err(FrameError::Io)
            .and_then(|()| process.read_header(&id));
        match header {
            Ok(header) => {
                if mode == Mode::Check || header == Header::Missing {
                    self.end_request(mode);
                }
                Ok(header)
            }
            Err(e) => Err(self.fail(mode, e)),
        }
    }

    fn slot(&mut self, mode: Mode) -> &mut Option<BatchProcess> {
        match mode {
            Mode::Batch => &mut self.batch,
            Mode::Check => &mut self.check,
        }
    }

    /// Ends the request in flight after a complete reply. A cancel that landed after the reply
    /// was complete has still killed the process: it is dropped so the next request starts a
    /// fresh one.
    fn end_request(&mut self, mode: Mode) {
        if self.control.end() {
            *self.slot(mode) = None;
        }
    }

    /// The request failed: the process is of no more use. Kills it, reaps it and says why: a
    /// cancel from another thread is [`Error::Cancelled`]; a process that ended is
    /// [`Error::GitFailed`] with its exit code and the head of its stderr; a reply that breaks
    /// the framing is [`Error::MalformedOutput`]; anything else is [`Error::GitIo`].
    fn fail(&mut self, mode: Mode, error: FrameError) -> Error {
        let cancelled = self.control.end();
        let label = mode.label();
        let Some(process) = self.slot(mode).take() else {
            return Error::malformed_output(label, "the process is gone");
        };
        let (status, stderr) = process.kill_and_report();
        if cancelled {
            return Error::cancelled(label);
        }
        let excerpt = stderr_excerpt(&stderr);
        let died = status.and_then(|s| s.code()).filter(|&code| code != 0);
        match error {
            FrameError::Malformed(m) => Error::malformed_output(label, m),
            FrameError::Eof | FrameError::Io(_) if died.is_some() || !excerpt.trim().is_empty() => {
                Error::git_failed(label, status.and_then(|s| s.code()), &excerpt)
            }
            FrameError::Io(e) => Error::git_io(label, &e),
            FrameError::Eof => Error::git_io(
                label,
                &io::Error::new(io::ErrorKind::UnexpectedEof, "ended without a full reply"),
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StreamState {
    Reading,
    Done,
    Failed,
}

/// The content of one object, read as it arrives. Made by [`ObjectReader::open`].
///
/// The kind and size are known at once ([`ObjectStream::kind`], [`ObjectStream::size`]); the bytes
/// come through [`Read`], so a caller can read just the start (to see whether it is binary) or
/// stop at a limit. The stream borrows the reader: no other request can be made until it is
/// dropped.
///
/// - **Dropping it half read** is safe. With less than [`DRAIN_LIMIT`] left, the rest is read
///   and thrown away (no allocation) and the process goes on. With more, the process is killed
///   and the next request starts a fresh one, which costs 15 to 45 ms: ask
///   [`ObjectReader::info`] first and do not open what will not be read.
/// - **Errors** come as `io::Error`s whose inner error is the engine's [`Error`]
///   (`e.get_ref().and_then(|e| e.downcast_ref::<Error>())`): [`Error::Cancelled`] after a
///   cancel, [`Error::GitFailed`] if the process died, [`Error::MalformedOutput`] for bad
///   framing. After an error the stream stays failed and every read fails. A reply whose end is
///   not the promised line feed is an error too, reported by the read that reaches it.
pub struct ObjectStream<'a> {
    reader: &'a mut ObjectReader,
    info: ObjectInfo,
    remaining: u64,
    state: StreamState,
}

impl ObjectStream<'_> {
    /// What the object is.
    pub fn kind(&self) -> ObjectKind {
        self.info.kind
    }

    /// The object's size in bytes: how many bytes the stream will give.
    pub fn size(&self) -> u64 {
        self.info.size
    }

    /// Reads what is left into a vector.
    fn read_all(&mut self) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        data.try_reserve_exact(self.remaining as usize)
            .map_err(|_| {
                Error::git_io(
                    Mode::Batch.label(),
                    &io::Error::new(
                        io::ErrorKind::OutOfMemory,
                        "the object does not fit in memory",
                    ),
                )
            })?;
        match self.read_to_end(&mut data) {
            Ok(_) => Ok(data),
            Err(e) => Err(error_of(e)),
        }
    }

    fn fail(&mut self, error: FrameError) -> io::Error {
        self.state = StreamState::Failed;
        let error = self.reader.fail(Mode::Batch, error);
        io::Error::other(error)
    }
}

/// The engine's [`Error`] inside an I/O error made by an [`ObjectStream`], or a plain I/O error
/// as one.
fn error_of(e: io::Error) -> Error {
    match e.get_ref().and_then(|inner| inner.downcast_ref::<Error>()) {
        Some(error) => error.clone(),
        None => Error::git_io(Mode::Batch.label(), &e),
    }
}

impl Read for ObjectStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.state {
            StreamState::Done => return Ok(0),
            StreamState::Failed => return Err(io::ErrorKind::BrokenPipe.into()),
            StreamState::Reading => {}
        }
        if buf.is_empty() {
            return Ok(0);
        }
        let mut n = 0;
        if self.remaining > 0 {
            let want = (buf.len() as u64).min(self.remaining) as usize;
            let process = self
                .reader
                .batch
                .as_mut()
                .expect("a stream owns its process");
            match process.read_content(&mut buf[..want]) {
                Ok(got) => n = got,
                Err(e) => return Err(self.fail(e)),
            }
            self.remaining -= n as u64;
        }
        if self.remaining == 0 {
            let process = self
                .reader
                .batch
                .as_mut()
                .expect("a stream owns its process");
            if let Err(e) = process.read_trailer() {
                return Err(self.fail(e));
            }
            self.state = StreamState::Done;
            self.reader.end_request(Mode::Batch);
        }
        Ok(n)
    }
}

impl Drop for ObjectStream<'_> {
    /// A reply dropped before its end must not leave its bytes in the pipe, where they would be
    /// taken for the next reply. Little left (under [`DRAIN_LIMIT`]): read it and throw it away.
    /// More, or the drain fails: kill the process; the next request starts a fresh one.
    fn drop(&mut self) {
        if self.state != StreamState::Reading {
            return;
        }
        let reader = &mut *self.reader;
        let drained = self.remaining < DRAIN_LIMIT
            && reader.batch.as_mut().is_some_and(|process| {
                process
                    .skip(self.remaining)
                    .and_then(|()| process.read_trailer())
                    .is_ok()
            });
        if drained {
            reader.end_request(Mode::Batch);
        } else {
            reader.control.end();
            reader.batch = None;
        }
    }
}

impl Drop for ObjectReader {
    /// Closes the stdin of both processes, which ends a healthy `cat-file`, waits up to
    /// 200 ms in all, then kills what remains (with everything it started) and reaps
    /// it: no zombie and no process left behind.
    fn drop(&mut self) {
        let mut processes: Vec<BatchProcess> = [self.batch.take(), self.check.take()]
            .into_iter()
            .flatten()
            .collect();
        for process in &mut processes {
            process.close_stdin();
        }
        let deadline = Instant::now() + SHUTDOWN_WAIT;
        for process in &processes {
            process.exited_within(deadline.saturating_duration_since(Instant::now()));
        }
        // Dropping a process that has not exited kills its group and reaps it.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Git;

    /// A killer for a process that does not matter: a real `git --version` stream's canceller.
    fn a_killer() -> (crate::GitStream, GitCancel) {
        let git = Git::start(None).expect("tests need git on PATH");
        let stream = git.command().arg("--version").stream().unwrap();
        let canceller = stream.canceller();
        (stream, canceller)
    }

    fn control() -> Control {
        Control {
            inner: Mutex::new(ControlInner {
                active: None,
                hit: false,
            }),
        }
    }

    #[test]
    fn a_cancel_with_nothing_in_flight_does_nothing_and_is_not_remembered() {
        let control = control();
        control.cancel();
        let (_stream, killer) = a_killer();
        control.begin(killer);
        assert!(
            !control.end(),
            "a cancel before the request must not hit it"
        );
    }

    #[test]
    fn a_cancel_during_a_request_is_reported_once_at_its_end() {
        let control = control();
        let (_stream, killer) = a_killer();
        control.begin(killer);
        control.cancel();
        assert!(control.end(), "the request was hit");
        assert!(!control.end(), "and the next end starts clean");
        let (_stream2, killer2) = a_killer();
        control.begin(killer2);
        assert!(!control.end(), "a request after a cancel is not hit");
    }

    #[test]
    fn a_cancel_after_the_end_does_nothing() {
        let control = control();
        let (_stream, killer) = a_killer();
        control.begin(killer);
        assert!(!control.end());
        control.cancel();
        assert!(!control.end());
    }
}
