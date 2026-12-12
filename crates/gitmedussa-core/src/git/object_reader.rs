//! Reading Git objects through long-lived `git cat-file` processes.

use std::io::{self, Read};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::git::batch::{BatchProcess, Ended, FrameError, Mode};
use crate::git::object::{Header, ObjectInfo, ObjectKind};
use crate::git::stream::stderr_excerpt;
use crate::git::{GitCancel, Repository};
use crate::oid::ObjectId;

/// How much of an abandoned reply is still read and thrown away; above it the process is killed
/// instead and a fresh one starts on the next request.
///
/// Draining costs what it costs `git` to produce and us to read the bytes: an estimate of a few
/// hundred microseconds per MiB for a stored blob and a few milliseconds for a well-compressed
/// one (only the start-up cost was measured: 15 to 45 ms, `spikes/git-cost`, more on Windows).
/// One MiB is well below the break-even by that estimate, so a reply that is nearly done, or
/// small, is drained and the process lives on. The reviewer's estimate is that up to 4 to 8 MiB
/// would still beat a restart, so the iteration's benchmark may tune this value. Callers that
/// only want to look at the start of a large object should ask [`ObjectReader::info`] first and
/// not open what they will not read.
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
///   every other run (they are typed runs of the engine): the safe options and environment,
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
///   output ends), and stderr is drained all the time so a chatty `git` never blocks.
/// - **A `git` that stays alive and silent** is the silence watchdog's business (see
///   [`USER_SILENCE`](crate::USER_SILENCE)): a request that gets no answer for the whole period
///   is asked about (a user's reader) or stopped (a refresh's reader, see
///   [`Repository::with_origin`]); a stop kills the process and fails the request with
///   [`Error::GitStopped`], and the next request starts a fresh process. A reader that is idle
///   between requests is never silent. The canceller still works at any time.
/// - **Shutdown.** Dropping the reader closes both stdins, waits up to 200 ms in all for the
///   processes to leave, then kills what remains: no zombie, nothing left running.
pub struct ObjectReader {
    repo: Repository,
    batch: Option<BatchProcess>,
    check: Option<BatchProcess>,
    control: Arc<Control>,
    /// A reply's content is still being read (or was abandoned without its `Drop` running, by
    /// `mem::forget`): the content process may hold bytes of it.
    batch_open: bool,
    /// Requests are refused if a cancel came after this mark ([`ObjectReader::set_ticket`]).
    ticket: Option<CancelTicket>,
    /// Runs after a process was started for a request and before the request is written.
    #[cfg(test)]
    start_hook: Option<Box<dyn Fn() + Send>>,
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
    /// makes several requests in a row needs a stop flag of its own between them. With nothing in
    /// flight it does nothing, so a cancel that arrives a moment late cannot spoil the request that
    /// follows. A reply that was already complete when the cancel arrived is still delivered.
    pub fn cancel(&self) {
        self.control.cancel();
    }
}

/// A mark taken from an [`ObjectCancel`] ([`ObjectCancel::ticket`]) and given to the reader
/// ([`ObjectReader::set_ticket`]): requests made afterwards are refused if a cancel came after the
/// mark was taken. Closes the window between a caller's own "is this still wanted" check and the
/// start of the request, in which a cancel finds nothing in flight: the mark counts cancels, and
/// a request is refused, under the same lock as the cancel, if the count moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelTicket(u64);

impl ObjectCancel {
    /// Cancels the request in flight only if its process has been answering it for `after` or
    /// longer: a request whose process is still starting, or nothing in flight, is left alone
    /// (and later requests are not refused). True if it cancelled.
    pub fn cancel_if_stalled(&self, after: Duration) -> bool {
        let mut inner = self.control.lock();
        let stalled = inner.active.is_some() && inner.since.is_some_and(|t| t.elapsed() >= after);
        if stalled {
            Control::cancel_locked(&mut inner);
        }
        stalled
    }

    /// The mark for [`ObjectReader::set_ticket`].
    pub fn ticket(&self) -> CancelTicket {
        CancelTicket(self.control.lock().cancels)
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
    /// The process serving the request in flight, once it is running and the request is about to
    /// be written.
    active: Option<GitCancel>,
    /// A new process is being started for the request: there is nothing to kill yet, so a cancel
    /// is only recorded.
    starting: bool,
    /// A cancel landed on the request in flight.
    hit: bool,
    /// Every cancel so far, whether it found a request or not (see [`CancelTicket`]).
    cancels: u64,
    /// When the request in flight was handed to a running process.
    since: Option<Instant>,
}

impl Control {
    fn lock(&self) -> MutexGuard<'_, ControlInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A request on a running process begins. False, and nothing begins, if a cancel came after
    /// `ticket` was taken.
    fn begin(&self, killer: GitCancel, ticket: Option<CancelTicket>) -> bool {
        let mut inner = self.lock();
        if ticket.is_some_and(|t| t.0 != inner.cancels) {
            return false;
        }
        inner.active = Some(killer);
        inner.since = Some(Instant::now());
        inner.starting = false;
        inner.hit = false;
        true
    }

    /// A request begins by starting its process. False, as for [`Control::begin`].
    fn starting(&self, ticket: Option<CancelTicket>) -> bool {
        let mut inner = self.lock();
        if ticket.is_some_and(|t| t.0 != inner.cancels) {
            return false;
        }
        inner.active = None;
        inner.starting = true;
        inner.hit = false;
        true
    }

    /// The process started for the request is running. False if a cancel landed while it was
    /// starting: the request is over (the control is idle again) and must not be sent.
    fn activate(&self, killer: GitCancel) -> bool {
        let mut inner = self.lock();
        inner.starting = false;
        if std::mem::take(&mut inner.hit) {
            return false;
        }
        inner.active = Some(killer);
        inner.since = Some(Instant::now());
        true
    }

    /// Ends the request in flight; true if a cancel hit it (and so killed its process).
    fn end(&self) -> bool {
        let mut inner = self.lock();
        inner.active = None;
        inner.since = None;
        inner.starting = false;
        std::mem::take(&mut inner.hit)
    }

    fn cancel(&self) {
        Self::cancel_locked(&mut self.lock());
    }

    fn cancel_locked(inner: &mut ControlInner) {
        inner.cancels += 1;
        if let Some(killer) = &inner.active {
            killer.cancel();
            inner.hit = true;
        } else if inner.starting {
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
                    starting: false,
                    hit: false,
                    cancels: 0,
                    since: None,
                }),
            }),
            batch_open: false,
            ticket: None,
            #[cfg(test)]
            start_hook: None,
        }
    }

    /// A handle that stops the request in flight from another thread.
    pub fn canceller(&self) -> ObjectCancel {
        ObjectCancel {
            control: Arc::clone(&self.control),
        }
    }

    /// From now on, refuses every request (with [`Error::Cancelled`], before it is written) if a
    /// cancel came after `ticket` was taken. The check is made under the lock a cancel takes,
    /// so a cancel either finds the request in flight or makes it refused.
    pub fn set_ticket(&mut self, ticket: CancelTicket) {
        self.ticket = Some(ticket);
    }

    /// Whether the caller gave the reader a ticket ([`ObjectReader::set_ticket`]).
    pub(crate) fn has_ticket(&self) -> bool {
        self.ticket.is_some()
    }

    /// The kind and size of an object, without its content. `None` if the repository has no such
    /// object.
    ///
    /// Blocks until `git` answers. A `git` that stays alive and silent is stopped when the user
    /// says so (or by itself for a refresh's reader), with [`Error::GitStopped`]; the
    /// [`ObjectCancel`] from [`ObjectReader::canceller`] ends it with [`Error::Cancelled`]. A
    /// `git` that dies is an error at once.
    pub fn info(&mut self, id: ObjectId) -> Result<Option<ObjectInfo>> {
        match self.request(Mode::Check, id)? {
            Header::Missing => Ok(None),
            Header::Found(info) => Ok(Some(info)),
        }
    }

    /// Starts reading an object: the kind and size at once, the bytes through [`Read`]. `None`
    /// if the repository has no such object.
    ///
    /// Blocks until `git` has answered with the header, and each read of the stream blocks until
    /// `git` sends more. A `git` that stays alive and silent is stopped when the user says so (or
    /// by itself for a refresh's reader), with [`Error::GitStopped`]; the [`ObjectCancel`] from
    /// [`ObjectReader::canceller`] ends it with [`Error::Cancelled`]. A `git` that dies is an
    /// error at once.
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
    ///
    /// Blocks until the whole object has arrived. A `git` that stays alive and silent is stopped
    /// when the user says so (or by itself for a refresh's reader), with [`Error::GitStopped`];
    /// the [`ObjectCancel`] from [`ObjectReader::canceller`] ends it with [`Error::Cancelled`].
    /// A `git` that dies is an error at once.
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
        if self.batch_open {
            // The stream of the last reply was never dropped (`mem::forget`): its unread bytes
            // may be in the pipe, where they would be taken for a header. Start afresh.
            self.batch = None;
            self.batch_open = false;
            self.control.end();
        }
        let slot = match mode {
            Mode::Batch => &mut self.batch,
            Mode::Check => &mut self.check,
        };
        let fresh = slot.is_none();
        let process = match slot {
            Some(process) => process,
            None => {
                if !self.control.starting(self.ticket) {
                    return Err(Error::cancelled(mode.label()));
                }
                match BatchProcess::start(&self.repo, mode) {
                    Ok(process) => slot.insert(process),
                    Err(e) => {
                        self.control.end();
                        return Err(e);
                    }
                }
            }
        };
        #[cfg(test)]
        if let Some(hook) = &self.start_hook {
            hook();
        }
        if fresh {
            // A cancel that came while the process was starting could not kill anything: it
            // cancels the request here, before it is written, and the process is kept.
            if !self.control.activate(process.canceller()) {
                return Err(Error::cancelled(mode.label()));
            }
        } else if !self.control.begin(process.canceller(), self.ticket) {
            return Err(Error::cancelled(mode.label()));
        }
        let header = process
            .send(&id)
            .map_err(FrameError::Io)
            .and_then(|()| process.read_header(&id));
        match header {
            Ok(header) => {
                if mode == Mode::Check || header == Header::Missing {
                    self.end_request(mode);
                } else {
                    self.batch_open = true;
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
        if mode == Mode::Batch {
            self.batch_open = false;
        }
        if self.control.end() {
            *self.slot(mode) = None;
        }
    }

    /// The request failed: the process is of no more use. Kills it, reaps it and says why: a
    /// cancel from another thread is [`Error::Cancelled`]; a process that ended is
    /// [`Error::GitFailed`] with its exit code and the head of its stderr; a reply that breaks
    /// the framing is [`Error::MalformedOutput`]; anything else is [`Error::GitIo`].
    fn fail(&mut self, mode: Mode, error: FrameError) -> Error {
        if mode == Mode::Batch {
            self.batch_open = false;
        }
        let cancelled = self.control.end();
        let label = mode.label();
        let Some(process) = self.slot(mode).take() else {
            return Error::malformed_output(label, "the process is gone");
        };
        let Ended {
            status,
            stderr,
            stopped,
        } = process.kill_and_report();
        if cancelled {
            return Error::cancelled(label);
        }
        if let Some(origin) = stopped {
            // The watchdog killed it: the next request starts a fresh process.
            return Error::git_stopped(label, origin);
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
            let Some(process) = self.reader.batch.as_mut() else {
                self.state = StreamState::Failed;
                return Err(io::ErrorKind::BrokenPipe.into());
            };
            match process.read_content(&mut buf[..want]) {
                Ok(got) => n = got,
                Err(e) => return Err(self.fail(e)),
            }
            self.remaining -= n as u64;
        }
        if self.remaining == 0 {
            let Some(process) = self.reader.batch.as_mut() else {
                self.state = StreamState::Failed;
                return Err(io::ErrorKind::BrokenPipe.into());
            };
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
            reader.batch_open = false;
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
        let stream = crate::git::run::version_stream(git.program()).unwrap();
        let canceller = stream.canceller();
        (stream, canceller)
    }

    fn control() -> Control {
        Control {
            inner: Mutex::new(ControlInner {
                active: None,
                starting: false,
                hit: false,
                cancels: 0,
                since: None,
            }),
        }
    }

    #[test]
    fn a_cancel_with_nothing_in_flight_does_nothing_and_is_not_remembered() {
        let control = control();
        control.cancel();
        let (_stream, killer) = a_killer();
        assert!(control.begin(killer, None));
        assert!(
            !control.end(),
            "a cancel before the request must not hit it"
        );
    }

    #[test]
    fn a_cancel_during_a_request_is_reported_once_at_its_end() {
        let control = control();
        let (_stream, killer) = a_killer();
        assert!(control.begin(killer, None));
        control.cancel();
        assert!(control.end(), "the request was hit");
        assert!(!control.end(), "and the next end starts clean");
        let (_stream2, killer2) = a_killer();
        assert!(control.begin(killer2, None));
        assert!(!control.end(), "a request after a cancel is not hit");
    }

    /// A real repository (empty) in a folder of its own, removed when dropped.
    struct Folder(std::path::PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn empty_repository(label: &str) -> (Folder, Repository) {
        let git = Git::start(None).expect("tests need git on PATH");
        let path =
            std::env::temp_dir().join(format!("gitmedussa-reader-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        crate::git::fixture_git(&path, &["init", "-q"]);
        let repo = git.open(&path).unwrap();
        (Folder(path), repo)
    }

    #[test]
    fn a_cancel_while_the_process_is_starting_cancels_the_request_and_keeps_the_process() {
        let (_folder, repo) = empty_repository("starting");
        let mut reader = ObjectReader::new(&repo);
        let cancel = reader.canceller();
        // Between the process being started and the request being written: the window in which
        // nothing could be killed yet.
        reader.start_hook = Some(Box::new(move || cancel.cancel()));
        let nowhere = ObjectId::from_bytes([0x5a; 20]);
        let err = reader.info(nowhere).unwrap_err();
        assert_eq!(err, Error::cancelled("git cat-file --batch-check"));
        assert!(reader.check.is_some(), "the fresh process is kept");
        reader.start_hook = None;
        assert_eq!(reader.info(nowhere).unwrap(), None);
    }

    #[test]
    fn a_request_after_a_cancel_newer_than_its_ticket_is_refused() {
        let (_folder, repo) = empty_repository("ticket");
        let mut reader = ObjectReader::new(&repo);
        let nowhere = ObjectId::from_bytes([0x5a; 20]);
        assert_eq!(reader.info(nowhere).unwrap(), None, "the process runs");
        let cancel = reader.canceller();
        let ticket = cancel.ticket();
        // Nothing is in flight: a plain cancel would be lost.
        cancel.cancel();
        reader.set_ticket(ticket);
        let err = reader.info(nowhere).unwrap_err();
        assert_eq!(err, Error::cancelled("git cat-file --batch-check"));
        assert!(
            reader.check.is_some(),
            "nothing was written: the process is kept"
        );
        let err = reader.open(nowhere).map(|_| ()).unwrap_err();
        assert_eq!(err, Error::cancelled("git cat-file --batch"));
        reader.set_ticket(cancel.ticket());
        assert_eq!(reader.info(nowhere).unwrap(), None, "a fresh ticket works");
    }

    #[test]
    fn a_cancel_during_start_up_is_not_remembered_for_the_next_request() {
        let control = control();
        assert!(control.starting(None));
        control.cancel();
        let (_stream, killer) = a_killer();
        assert!(!control.activate(killer), "the request was cancelled");
        let (_stream2, killer2) = a_killer();
        assert!(control.starting(None));
        assert!(control.activate(killer2), "the next one is not");
        assert!(!control.end());
    }

    fn canceller_of(control: &Arc<Control>) -> ObjectCancel {
        ObjectCancel {
            control: Arc::clone(control),
        }
    }

    #[test]
    fn a_stalled_cancel_leaves_a_starting_process_and_an_idle_reader_alone() {
        let control = Arc::new(control());
        let cancel = canceller_of(&control);
        let ticket = cancel.ticket();
        assert!(
            !cancel.cancel_if_stalled(Duration::ZERO),
            "nothing in flight"
        );
        assert_eq!(cancel.ticket(), ticket, "later requests are not refused");
        assert!(control.starting(Some(ticket)));
        std::thread::sleep(Duration::from_millis(20));
        assert!(
            !cancel.cancel_if_stalled(Duration::from_millis(10)),
            "still starting"
        );
        let (_stream, killer) = a_killer();
        assert!(control.activate(killer), "the request goes on");
        assert!(!control.end());
    }

    #[test]
    fn a_stalled_cancel_hits_only_a_request_answered_for_long_enough() {
        let control = Arc::new(control());
        let cancel = canceller_of(&control);
        let (_stream, killer) = a_killer();
        assert!(control.begin(killer, None));
        assert!(!cancel.cancel_if_stalled(Duration::from_secs(10)), "young");
        std::thread::sleep(Duration::from_millis(20));
        assert!(
            cancel.cancel_if_stalled(Duration::from_millis(10)),
            "stalled"
        );
        assert!(control.end(), "the request was hit");
    }

    #[test]
    fn a_cancel_after_the_end_does_nothing() {
        let control = control();
        let (_stream, killer) = a_killer();
        assert!(control.begin(killer, None));
        assert!(!control.end());
        control.cancel();
        assert!(!control.end());
    }

    // ---- silence: a request that gets no answer -------------------------------------------

    use crate::git::silence::{Hub, Limits, RunOrigin, SilenceAnswer, SilenceEvent};
    use crate::test_support::{install_fake_git, TempDir};

    type Watched = (
        TempDir,
        Folder,
        ObjectReader,
        Arc<Hub>,
        Arc<Mutex<Vec<SilenceEvent>>>,
    );

    /// A reader whose `cat-file` is the fake in `mode`, and the hub that watches it.
    fn watched_reader(label: &str, mode: &str, user: Duration) -> Watched {
        let (folder, real) = empty_repository(label);
        let dir = TempDir::new(label);
        let program = install_fake_git(&dir.path().join("bin"), mode);
        // Start it once first: the first start of a new program can be slow on some systems.
        crate::test_support::warm_up(&program);
        // The clock moves only when the test moves it: silence never depends on the machine.
        let hub = Hub::with_manual_clock(Limits {
            user,
            refresh: Duration::from_secs(600),
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        hub.listen(move |event| sink.lock().unwrap().push(event));
        let git = Git::watched_by(program, &hub, RunOrigin::User);
        let reader = ObjectReader::new(&real.with_git(git));
        (dir, folder, reader, hub, events)
    }

    /// Moves the hub's clock by `step` again and again until `done` holds. Upper-bounded by a
    /// real wait only.
    fn advance_until(hub: &Arc<Hub>, step: Duration, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "never: {what}");
            hub.advance(step);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_request_without_an_answer_asks_and_stop_restarts_the_reader_on_next_use() {
        let (dir, _folder, mut reader, hub, events) = watched_reader(
            "silent-request",
            "cat-silent-once",
            Duration::from_millis(300),
        );
        let nowhere = ObjectId::from_bytes([0x5a; 20]);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = reader.info(nowhere);
            let _ = tx.send((reader, result));
        });
        // The first process must have started (it leaves its marker, then beats): a stop that
        // lands before that would leave nothing behind for the restarted reader to find.
        crate::test_support::wait_for_file(&dir.path().join("bin").join("heartbeat"));
        advance_until(&hub, Duration::from_millis(300), "the question", || {
            events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, SilenceEvent::Silent { commands } if !commands.is_empty()))
        });
        // The user answers what the question named.
        let named = events
            .lock()
            .unwrap()
            .iter()
            .find_map(|e| match e {
                SilenceEvent::Silent { commands } if !commands.is_empty() => Some(commands.clone()),
                _ => None,
            })
            .unwrap();
        hub.answer(SilenceAnswer::Stop, &named);
        let (mut reader, result) = rx
            .recv_timeout(Duration::from_secs(20))
            .expect("the request ended");
        let err = result.unwrap_err();
        assert_eq!(
            err,
            Error::git_stopped("git cat-file --batch-check", RunOrigin::User)
        );
        assert!(reader.check.is_none(), "the stopped process is dropped");
        assert_eq!(
            reader.info(nowhere).unwrap(),
            None,
            "the next request works"
        );
    }

    #[test]
    fn a_reader_that_is_idle_is_not_silent() {
        let (dir, _folder, mut reader, hub, events) =
            watched_reader("idle-reader", "cat-silent-once", Duration::from_millis(200));
        std::fs::write(dir.path().join("bin").join("cat-once"), b"x").unwrap();
        let nowhere = ObjectId::from_bytes([0x5a; 20]);
        // The first request pays for starting the process, which may take a while on a loaded
        // machine; what matters is what happens while the reader is idle after it.
        assert_eq!(reader.info(nowhere).unwrap(), None);
        events.lock().unwrap().clear();
        // A long time passes with no request outstanding: that is not Git being silent.
        hub.advance(Duration::from_secs(60));
        assert_eq!(*events.lock().unwrap(), Vec::new());
        assert_eq!(reader.info(nowhere).unwrap(), None);
        assert_eq!(*events.lock().unwrap(), Vec::new());
    }
}
