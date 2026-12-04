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

/// Reads Git objects (blobs, trees, commits, tags) through long-lived `git cat-file` processes.
pub struct ObjectReader {
    repo: Repository,
    batch: Option<BatchProcess>,
    check: Option<BatchProcess>,
    control: Arc<Control>,
}

/// Stops the request an [`ObjectReader`] is serving, from any thread.
#[derive(Clone)]
pub struct ObjectCancel {
    control: Arc<Control>,
}

impl ObjectCancel {
    /// Stops the request in flight, if any.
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

    /// Reads a whole object into memory, if it is at most `cap` bytes.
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
        if slot.is_none() {
            *slot = Some(BatchProcess::start(&self.repo, mode)?);
        }
        let process = slot.as_mut().expect("just started");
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
        let died = status
            .and_then(|s| s.code())
            .filter(|&code| code != 0)
            .or(None);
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
    /// [`SHUTDOWN_WAIT`] in all, then kills what remains (with everything it started) and reaps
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
