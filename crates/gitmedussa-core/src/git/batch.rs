//! One long-lived `git cat-file` process and the exact-length framing of its replies.
//!
//! The same code serves both programs: `--batch` (header and content) and `--batch-check` (header
//! only). A request is the object id in hex and a line feed. The reply is a header line (see
//! `object.rs`) and, for `--batch` and an object that exists, exactly `size` bytes and a line
//! feed. Nothing is read by looking for a delimiter in the content, so any bytes are safe.
//!
//! Nothing here decides what to do about a failure: every method reports it and the caller
//! (`object_reader.rs`) kills the process and starts a fresh one on the next request.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{ChildStdin, ExitStatus};
use std::time::Duration;

use crate::error::{Error, Result};
use crate::git::object::{parse_header, Header, HeaderError, MAX_HEADER_LEN};
use crate::git::stream::GitStream;
use crate::git::{GitCancel, Repository, Run, RunOrigin};
use crate::oid::ObjectId;

/// Which `cat-file` program a process runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// `cat-file --batch`: header and content.
    Batch,
    /// `cat-file --batch-check`: header only. (`--batch-command`, which would let one process do
    /// both, only exists from Git 2.36; the floor is 2.31.)
    Check,
}

impl Mode {
    pub(crate) fn flag(self) -> &'static str {
        match self {
            Mode::Batch => "--batch",
            Mode::Check => "--batch-check",
        }
    }

    /// The command in words, for error messages.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Mode::Batch => "git cat-file --batch",
            Mode::Check => "git cat-file --batch-check",
        }
    }

    /// Size of the read buffer: `--batch` replies carry content, `--batch-check` replies are
    /// headers of a few dozen bytes.
    fn buffer_len(self) -> usize {
        match self {
            Mode::Batch => 16 * 1024,
            Mode::Check => 256,
        }
    }
}

/// How a killed process ended.
pub(crate) struct Ended {
    pub(crate) status: Option<ExitStatus>,
    pub(crate) stderr: Vec<u8>,
    /// Set, with who started the run, when the silence watchdog had stopped the process.
    pub(crate) stopped: Option<RunOrigin>,
}

/// What went wrong while talking to the process.
#[derive(Debug)]
pub(crate) enum FrameError {
    /// The process closed its output before the reply was complete.
    Eof,
    /// Reading or writing a pipe failed.
    Io(io::Error),
    /// The bytes do not follow the framing.
    Malformed(Malformed),
}

/// The ways a reply can break the framing.
#[derive(Debug)]
pub(crate) enum Malformed {
    Header(HeaderError),
    /// The byte after the content is not a line feed.
    Trailer,
}

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Malformed::Header(e) => e.fmt(f),
            Malformed::Trailer => f.write_str("a reply's content is not followed by a line feed"),
        }
    }
}

impl From<io::Error> for FrameError {
    fn from(e: io::Error) -> FrameError {
        FrameError::Io(e)
    }
}

/// A running `cat-file` with its stdin and its buffered stdout. Stderr is drained and kept (the
/// first 16 KiB) by the [`GitStream`] behind it.
pub(crate) struct BatchProcess {
    stdin: Option<ChildStdin>,
    out: BufReader<GitStream>,
}

impl BatchProcess {
    /// Starts the process in `repo`. The first start costs about 15 to 45 ms (the `git-cost`
    /// spike), so the reader only does it on first use.
    pub(crate) fn start(repo: &Repository, mode: Mode) -> Result<BatchProcess> {
        let mut stream = repo.stream(Run::Objects(mode))?;
        let stdin = stream.take_stdin();
        Ok(BatchProcess {
            stdin,
            out: BufReader::with_capacity(mode.buffer_len(), stream),
        })
    }

    /// A handle that kills the process (and anything it started) from another thread.
    pub(crate) fn canceller(&self) -> GitCancel {
        self.out.get_ref().canceller()
    }

    /// Writes the request for `id`: 40 hex digits and a line feed, built on the stack. Only an
    /// [`ObjectId`] can be requested, so the line can hold nothing else.
    pub(crate) fn send(&mut self, id: &ObjectId) -> io::Result<()> {
        let hex = id.to_hex();
        let mut line = [b'\n'; 41];
        line[..40].copy_from_slice(hex.as_str().as_bytes());
        match &mut self.stdin {
            Some(stdin) => stdin.write_all(&line),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }

    /// Reads the header line that answers a request for `asked`.
    pub(crate) fn read_header(
        &mut self,
        asked: &ObjectId,
    ) -> std::result::Result<Header, FrameError> {
        let mut line = [0u8; MAX_HEADER_LEN];
        let mut len = 0;
        loop {
            let available = match self.out.fill_buf() {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            };
            if available.is_empty() {
                return Err(FrameError::Eof);
            }
            let (take, found) = match available.iter().position(|&b| b == b'\n') {
                Some(at) => (at, true),
                None => (available.len(), false),
            };
            if len + take > MAX_HEADER_LEN {
                return Err(FrameError::Malformed(Malformed::Header(
                    HeaderError::TooLong,
                )));
            }
            line[len..len + take].copy_from_slice(&available[..take]);
            len += take;
            self.out.consume(take + usize::from(found));
            if found {
                break;
            }
        }
        parse_header(&line[..len], asked).map_err(|e| FrameError::Malformed(Malformed::Header(e)))
    }

    /// Reads up to `buf.len()` bytes of content. `Ok(0)` for a non-empty `buf` is the end of the
    /// process's output, which in the middle of a reply is [`FrameError::Eof`].
    pub(crate) fn read_content(
        &mut self,
        buf: &mut [u8],
    ) -> std::result::Result<usize, FrameError> {
        loop {
            match self.out.read(buf) {
                Ok(0) => return Err(FrameError::Eof),
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// Reads the line feed that ends a reply's content.
    pub(crate) fn read_trailer(&mut self) -> std::result::Result<(), FrameError> {
        let mut byte = [0u8; 1];
        self.read_content(&mut byte)?;
        if byte[0] == b'\n' {
            Ok(())
        } else {
            Err(FrameError::Malformed(Malformed::Trailer))
        }
    }

    /// Reads and drops `len` bytes of content, without allocating.
    pub(crate) fn skip(&mut self, mut len: u64) -> std::result::Result<(), FrameError> {
        while len > 0 {
            let available = match self.out.fill_buf() {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            };
            if available.is_empty() {
                return Err(FrameError::Eof);
            }
            let n = (available.len() as u64).min(len) as usize;
            self.out.consume(n);
            len -= n as u64;
        }
        Ok(())
    }

    /// Closes the process's stdin, which ends a healthy `cat-file`.
    pub(crate) fn close_stdin(&mut self) {
        self.stdin = None;
    }

    /// Waits up to `limit` for the process to exit by itself.
    pub(crate) fn exited_within(&self, limit: Duration) -> bool {
        self.out.get_ref().exited_within(limit)
    }

    /// Kills the process and everything it started, reaps it, and returns how it ended and the
    /// head of what it wrote on stderr. A process that had already exited keeps its real exit
    /// status. The exit status is `None` if it could not be read, or if the process had been
    /// stopped for not answering (then [`Ended::stopped`] holds the error).
    pub(crate) fn kill_and_report(self) -> Ended {
        let BatchProcess { stdin, out } = self;
        drop(stdin);
        let stream = out.into_inner();
        stream.kill();
        match stream.finish_with_stderr() {
            Ok((status, stderr)) => Ended {
                status: Some(status),
                stderr,
                stopped: None,
            },
            Err(error) => Ended {
                status: None,
                stderr: Vec::new(),
                stopped: match error {
                    Error::GitStopped { origin, .. } => Some(origin),
                    _ => None,
                },
            },
        }
    }
}
