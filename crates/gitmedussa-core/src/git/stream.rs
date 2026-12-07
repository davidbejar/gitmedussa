//! A running `git` whose stdout is read as it arrives.

use std::io::{self, Read};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::error::{Error, Result};
use crate::git::silence::{Entry, Policy, Stop, Watch};
use crate::git::tree::ProcessTree;

/// How much of stderr is kept for the error message. The rest is read and thrown away, so a
/// `git` that writes megabytes there neither blocks nor fills memory.
const STDERR_KEEP_BYTES: usize = 16 * 1024;

/// How long [`GitStream::finish`] waits for the stderr reader after `git` has exited. Only a
/// process that `git` started and that still holds stderr open can make it wait that long.
const STDERR_WAIT: Duration = Duration::from_secs(2);

/// How long [`GitStream::finish`] waits for a process that was stopped for not answering to end
/// before it gives up on it (a process stuck in the kernel, on an unreachable share).
const STUCK_LIMIT: Duration = Duration::from_secs(30);

/// How long to pause between two looks at whether `git` has exited, after `waited` so far. Short
/// at first, so a run that ends at once is noticed at once, and an eighth of the wait after
/// that, up to a quarter of a second: a process that never ends is not looked at 50 times a
/// second for ever.
fn poll_pause(waited: Duration) -> Duration {
    (waited / 8).clamp(Duration::from_micros(50), Duration::from_millis(250))
}

/// Stack of the stderr reader thread: it only copies bytes.
const STDERR_THREAD_STACK: usize = 64 * 1024;

/// The child and its group, shared by the stream and its cancellers. The lock is never held
/// while waiting, only for a `try_wait` or a kill, so a cancel never waits behind a reader.
pub(crate) struct Shared {
    state: Mutex<State>,
}

struct State {
    child: Child,
    tree: ProcessTree,
    /// Set once the child has been reaped; after that its pid and group are never signalled.
    exit: Option<ExitStatus>,
    /// A test's stand-in for a process the system will not let die: dropping the stream then
    /// kills nothing.
    #[cfg(test)]
    unkillable: bool,
}

impl State {
    /// Kills the process and everything it started (what dropping a stream does).
    fn kill_group(&mut self) {
        #[cfg(test)]
        if self.unkillable {
            return; // a test's process that will not die
        }
        self.tree.kill();
        let _ = self.child.kill();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic while holding this lock leaves nothing half-done worth refusing.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Kills the whole group if the child has not been reaped yet.
    fn kill(&self) {
        let mut state = self.lock();
        if state.exit.is_none() {
            state.tree.kill();
            let _ = state.child.kill();
        }
    }
}

impl Stop for Shared {
    fn stop_silent(&self, entry: &Entry) -> bool {
        let mut state = self.lock();
        if state.exit.is_some() {
            return false;
        }
        match state.child.try_wait() {
            Ok(None) => {
                entry.mark_stopped();
                state.tree.kill();
                let _ = state.child.kill();
                true
            }
            // It has just ended by itself: that stays its outcome. Reaping it here makes sure
            // nothing kills a process id that is free again.
            Ok(Some(status)) => {
                state.exit = Some(status);
                false
            }
            Err(_) => false,
        }
    }
}

/// A running `git` whose stdout is read through [`Read`], started by one of the engine's typed
/// runs.
///
/// - **Reading.** Read in large blocks (for example through a 64 KiB `BufReader`) on the
///   caller's own thread; reads block until `git` writes. Stderr is collected on a small thread
///   of its own (the first 16 KiB are kept, the rest is drained), so a full stderr pipe never
///   stalls `git`.
/// - **Finishing.** After the last byte, call [`GitStream::finish`]: it reaps `git` and turns a
///   non-zero exit into [`Error::GitFailed`]. Finishing early closes our end of stdout first, so
///   a `git` still writing stops with a broken pipe instead of blocking.
/// - **Stopping.** Dropping the stream without finishing kills `git` and everything it started
///   (see `tree.rs`) and reaps it: no zombie and no orphan. The wait for the exit is bounded (30 s): a
///   process the system will not let die is left to it, so a drop never hangs. To stop a read that is blocked on
///   another thread (the loader waits half a second for the first line without a commit-graph),
///   call [`GitCancel::cancel`] from a [`GitStream::canceller`]: the blocked read then returns
///   end of file and the stream's owner drops or finishes it.
/// - **Silence.** A read that has blocked for the whole silent period (see `silence.rs`) is
///   asked about or stopped, by the shared watchdog thread, which kills the process like a
///   cancel does; the read then returns end of file, and [`GitStream::finish`] gives
///   [`Error::GitStopped`] instead of [`Error::GitFailed`]. What was read before stays read.
///   Time spent outside a read (a consumer that is slow) never counts.
///
/// Git's own output buffering decides when bytes arrive: by default `git log` flushes after every
/// commit when stdout is a pipe; `GIT_FLUSH=0` (set by the history's typed run) makes it write in
/// larger blocks, as the `git-cost` spike measured.
pub struct GitStream {
    label: String,
    stdin: Option<ChildStdin>,
    stdout: Option<ChildStdout>,
    shared: Arc<Shared>,
    stderr: Option<Receiver<Vec<u8>>>,
    /// The thread that reads stderr; joined by `finish` once it has reported.
    stderr_thread: Option<std::thread::JoinHandle<()>>,
    /// Watches the run for silence (see `silence.rs`); `None` for a run no policy covers.
    watch: Option<Watch>,
    /// How long a run that was stopped may stay unreaped before `finish` gives up on it.
    reap_limit: Duration,
    finished: bool,
}

/// Stops a [`GitStream`] from any thread. Cheap to clone; `Send` and `Sync`.
#[derive(Clone)]
pub struct GitCancel {
    shared: Arc<Shared>,
}

impl GitCancel {
    /// Kills `git` and everything it started, unless it has already been reaped. Returns at once;
    /// the stream's reads then reach end of file and its owner reaps `git` by finishing or
    /// dropping the stream. Calling it again, or after the end, does nothing.
    pub fn cancel(&self) {
        self.shared.kill();
    }
}

#[cfg(test)]
impl GitCancel {
    /// Whether the process has been waited for (and so is no zombie).
    pub(crate) fn was_reaped(&self) -> bool {
        self.shared.lock().exit.is_some()
    }
}

impl std::fmt::Debug for GitCancel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GitCancel")
    }
}

impl GitStream {
    /// Starts `cmd` (already set up with piped stdout and stderr). On failure, the label and the
    /// system error come back for the caller to map.
    pub(crate) fn spawn(
        mut cmd: Command,
        label: String,
        policy: Option<&Policy>,
    ) -> std::result::Result<GitStream, (String, io::Error)> {
        let mut tree = ProcessTree::prepare(&mut cmd);
        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) => return Err((label, e)),
        };
        tree.adopt(&child);
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr_pipe = child.stderr.take();
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                child,
                tree,
                exit: None,
                #[cfg(test)]
                unkillable: false,
            }),
        });
        let watch = policy.and_then(|policy| {
            Watch::register(
                policy,
                &label,
                Arc::downgrade(&shared) as std::sync::Weak<dyn Stop>,
            )
        });
        let (tx, rx) = mpsc::sync_channel(1);
        let started = std::thread::Builder::new()
            .name("git-stderr".into())
            .stack_size(STDERR_THREAD_STACK)
            .spawn(move || {
                let kept = stderr_pipe.map(collect_stderr).unwrap_or_default();
                let _ = tx.send(kept); // the stream may be gone: nobody to tell
            });
        let stream = GitStream {
            label,
            stdin,
            stdout,
            shared,
            stderr: Some(rx),
            stderr_thread: None,
            watch,
            reap_limit: STUCK_LIMIT,
            finished: false,
        };
        match started {
            Ok(thread) => {
                let mut stream = stream;
                stream.stderr_thread = Some(thread);
                Ok(stream)
            }
            Err(e) => {
                let label = stream.label.clone();
                drop(stream); // kills and reaps the child
                Err((label, e))
            }
        }
    }

    /// The command in words, for example `git log`.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The pipe to `git`'s stdin, once, if the run was built with a piped stdin (see
    /// the typed runs); `None` otherwise. Dropping it closes `git`'s stdin.
    pub(crate) fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.stdin.take()
    }

    /// Kills `git` and everything it started, unless it has already been reaped. The stream stays
    /// to be finished or dropped (which reaps).
    pub(crate) fn kill(&self) {
        self.shared.kill();
    }

    /// Waits up to `limit` for `git` to exit by itself and reaps it if it does. True when it has
    /// exited (and been reaped). Polls, without holding the lock between polls.
    pub(crate) fn exited_within(&self, limit: Duration) -> bool {
        let start = std::time::Instant::now();
        let mut pause = Duration::from_millis(1);
        loop {
            {
                let mut state = self.shared.lock();
                if state.exit.is_some() {
                    return true;
                }
                match state.child.try_wait() {
                    Ok(Some(status)) => {
                        state.exit = Some(status);
                        return true;
                    }
                    Ok(None) => {}
                    Err(_) => return false,
                }
            }
            if start.elapsed() >= limit {
                return false;
            }
            std::thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(10));
        }
    }

    /// A handle that stops this run from another thread.
    pub fn canceller(&self) -> GitCancel {
        GitCancel {
            shared: Arc::clone(&self.shared),
        }
    }

    /// Ends the run: closes our end of stdout, waits for `git` to exit and reaps it, and reports
    /// how it ended. `Ok` for exit code 0; otherwise [`Error::GitFailed`] with the exit code
    /// (`None` on macOS when it was killed by a signal, after [`GitCancel::cancel`] for example;
    /// on Windows a cancelled run exits with code 1) and a short excerpt of stderr. A cancel
    /// cannot be told from a failure by the error alone: the caller that cancelled knows it did.
    pub fn finish(mut self) -> Result<()> {
        self.finished = true;
        drop(self.stdout.take());
        let status = self.wait()?;
        if let Some(stopped) = self.stopped_error(status) {
            return Err(stopped);
        }
        if status.success() {
            return Ok(());
        }
        let stderr = self.take_stderr();
        Err(Error::git_failed(
            self.label.as_str(),
            status.code(),
            &stderr_excerpt(&stderr),
        ))
    }

    /// Like [`GitStream::finish`], but hands back the exit status and the kept stderr (up to
    /// 16 KiB) instead of an error, for a caller that recognises particular failures.
    pub(crate) fn finish_with_stderr(mut self) -> Result<(ExitStatus, Vec<u8>)> {
        self.finished = true;
        drop(self.stdout.take());
        let status = self.wait()?;
        if let Some(stopped) = self.stopped_error(status) {
            return Err(stopped);
        }
        Ok((status, self.take_stderr()))
    }

    /// [`Error::GitStopped`] when the watchdog killed this run for not answering and `status` is
    /// how it ended (see [`Watch::stopped_error`]). Reaps the stderr thread, so nothing of a
    /// stopped run is left.
    fn stopped_error(&mut self, status: ExitStatus) -> Option<Error> {
        let stopped = self.watch.as_ref()?.stopped_error(Some(status))?;
        drop(self.take_stderr());
        Some(stopped)
    }

    /// What the stderr thread kept; empty if it does not report in time.
    fn take_stderr(&mut self) -> Vec<u8> {
        let kept = self
            .stderr
            .take()
            .and_then(|rx| rx.recv_timeout(STDERR_WAIT).ok());
        if kept.is_some() {
            // It has reported, so it is ending: joining it cannot wait.
            if let Some(thread) = self.stderr_thread.take() {
                let _ = thread.join();
            }
        }
        kept.unwrap_or_default()
    }

    /// Waits for the child and reaps it. While a [`GitCancel`] exists the lock is not held
    /// during the wait (it polls, so a cancel can still get in); without one, nobody else can
    /// reach the child, so it blocks in `wait` and returns the moment `git` exits.
    fn wait(&self) -> Result<ExitStatus> {
        if let Some(watch) = &self.watch {
            // A watched run is polled: the watchdog must always be able to take the lock to stop
            // a `git` that closed its output and then never exits, and a blocking `wait` cannot
            // be interrupted without a signal handler or a platform call (no new `unsafe`).
            // Measured on one-shot runs of a fake `git` (about 3 ms each): the first pause is
            // 50 microseconds, and the difference to the blocking wait is below the noise (a
            // few hundredths of a millisecond per run).
            watch.blocked();
            let status = self.poll_exit();
            watch.unblocked();
            return status;
        }
        if Arc::strong_count(&self.shared) == 1 {
            let mut state = self.shared.lock();
            if let Some(status) = state.exit {
                return Ok(status);
            }
            let status = state
                .child
                .wait()
                .map_err(|e| Error::git_io(self.label.as_str(), &e))?;
            state.exit = Some(status);
            return Ok(status);
        }
        self.poll_exit()
    }

    /// Polls for the exit of the child without holding the lock between polls, with a pause that
    /// grows with the wait ([`poll_pause`]). A run the watchdog has stopped is given up on after
    /// `reap_limit` when its process still has not ended: a process stuck in the kernel is not
    /// polled for ever. The run then ends with [`Error::GitStopped`] (told to a refresh's
    /// listener once), and the process is left to the system.
    fn poll_exit(&self) -> Result<ExitStatus> {
        let start = std::time::Instant::now();
        let mut stopped_since: Option<std::time::Instant> = None;
        loop {
            {
                let mut state = self.shared.lock();
                if let Some(status) = state.exit {
                    return Ok(status);
                }
                match state.child.try_wait() {
                    Ok(Some(status)) => {
                        state.exit = Some(status);
                        return Ok(status);
                    }
                    Ok(None) => {}
                    Err(e) => return Err(Error::git_io(self.label.as_str(), &e)),
                }
            }
            if let Some(watch) = self.watch.as_ref().filter(|w| w.was_stopped()) {
                let since = *stopped_since.get_or_insert_with(std::time::Instant::now);
                if since.elapsed() >= self.reap_limit {
                    if let Some(stopped) = watch.stopped_error(None) {
                        return Err(stopped);
                    }
                }
            }
            std::thread::sleep(poll_pause(start.elapsed()));
        }
    }
}

impl Read for GitStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match (&mut self.stdout, &self.watch) {
            (Some(stdout), Some(watch)) => {
                // Silent means blocked here, not slow elsewhere: only this call counts.
                watch.blocked();
                let read = stdout.read(buf);
                watch.unblocked();
                read
            }
            (Some(stdout), None) => stdout.read(buf),
            (None, _) => Ok(0),
        }
    }
}

impl Drop for GitStream {
    /// Kills `git` and what it started and reaps it. The wait is bounded like `finish`'s: a
    /// process the system will not let die (stuck in the kernel) is given up on after
    /// `reap_limit`, and left to the system, so that dropping a stream cannot hang a thread for
    /// ever. The lock is not held between polls.
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        // The stderr thread is not joined: it ends by itself when the last writer is gone.
        drop(self.stdout.take());
        {
            let mut state = self.shared.lock();
            if state.exit.is_some() {
                return;
            }
            state.kill_group();
        }
        let start = std::time::Instant::now();
        loop {
            {
                let mut state = self.shared.lock();
                match state.child.try_wait() {
                    Ok(Some(status)) => {
                        state.exit = Some(status);
                        if let Some(watch) = &self.watch {
                            // Tells a refresh's listener, once, that its run was stopped.
                            let _ = watch.stopped_error(Some(status));
                        }
                        return;
                    }
                    Ok(None) => {}
                    Err(_) => return,
                }
            }
            if start.elapsed() >= self.reap_limit {
                return; // given up on: the process is left to the system
            }
            std::thread::sleep(poll_pause(start.elapsed()));
        }
    }
}

impl std::fmt::Debug for GitStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GitStream")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
impl GitStream {
    /// The run's watch.
    pub(crate) fn watch_of(&self) -> Option<&Watch> {
        self.watch.as_ref()
    }

    /// A weak hold on the process and its pipes: dead once the stream is finished or dropped.
    pub(crate) fn weak_shared(&self) -> std::sync::Weak<Shared> {
        Arc::downgrade(&self.shared)
    }

    /// Waits until `git` has ended and the system has given its status to the process handle,
    /// without recording the exit in the shared state: the state in which a run has ended by
    /// itself and nobody has noticed yet. False if it has not ended after a generous limit.
    pub(crate) fn ended_but_not_noticed(&self) -> bool {
        let end = std::time::Instant::now() + Duration::from_secs(20);
        while std::time::Instant::now() < end {
            if matches!(self.shared.lock().child.try_wait(), Ok(Some(_))) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    /// Makes the process behave, for this stream's drop, as one the system will not let die.
    pub(crate) fn pretend_unkillable(&self) {
        self.shared.lock().unkillable = true;
    }

    /// Sets how long `finish` waits for a stopped process before it gives up on it.
    pub(crate) fn set_reap_limit(&mut self, limit: Duration) {
        self.reap_limit = limit;
    }

    /// Waits (up to a generous limit) until the stderr thread has ended; false if it has not.
    pub(crate) fn stderr_thread_ends(&self) -> bool {
        let end = std::time::Instant::now() + Duration::from_secs(20);
        while std::time::Instant::now() < end {
            if self.stderr_thread.as_ref().is_none_or(|t| t.is_finished()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }
}

/// Reads stderr to the end, keeping only the first [`STDERR_KEEP_BYTES`].
fn collect_stderr(mut pipe: impl Read) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match pipe.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let room = STDERR_KEEP_BYTES - kept.len();
                kept.extend_from_slice(&buf[..n.min(room)]);
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    kept
}

/// The part of stderr worth showing: from Git's first `fatal:` or `error:` line on, when there is
/// one (warnings and hints come before it), else all of it. [`Error::git_failed`] then trims and
/// cuts it.
pub(crate) fn stderr_excerpt(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.starts_with("fatal: ") || line.starts_with("error: ") {
            return text[offset..].to_string();
        }
        offset += line.len();
    }
    text.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_excerpt_starts_at_the_first_fatal_line() {
        let stderr = b"warning: a\nhint: b\nfatal: bad object HEAD\nmore\n";
        assert_eq!(stderr_excerpt(stderr), "fatal: bad object HEAD\nmore\n");
    }

    #[test]
    fn the_excerpt_starts_at_the_first_error_line() {
        assert_eq!(stderr_excerpt(b"hint: x\nerror: y\n"), "error: y\n");
    }

    #[test]
    fn without_a_fatal_line_the_excerpt_is_everything() {
        assert_eq!(stderr_excerpt(b"something odd\n"), "something odd\n");
    }

    #[test]
    fn stderr_is_drained_but_only_the_head_is_kept() {
        let big = vec![b'x'; 5 * 1024 * 1024];
        let kept = collect_stderr(&big[..]);
        assert_eq!(kept.len(), STDERR_KEEP_BYTES);
    }

    #[test]
    fn the_pause_between_looks_grows_with_the_wait_and_is_capped() {
        let ms = Duration::from_millis;
        assert_eq!(poll_pause(Duration::ZERO), Duration::from_micros(50));
        assert!(poll_pause(ms(16)) >= ms(2) && poll_pause(ms(16)) <= ms(3));
        assert!(poll_pause(ms(800)) >= ms(100));
        assert_eq!(poll_pause(Duration::from_secs(5)), ms(250));
        assert_eq!(poll_pause(Duration::from_secs(3600)), ms(250));
        let mut before = Duration::ZERO;
        for waited in 0..3000 {
            let pause = poll_pause(ms(waited));
            assert!(pause >= before, "the pause never shrinks");
            before = pause;
        }
    }

    #[test]
    fn streams_and_cancellers_cross_threads() {
        fn assert_send<T: Send>() {}
        fn assert_sync<T: Sync>() {}
        assert_send::<GitStream>();
        assert_send::<GitCancel>();
        assert_sync::<GitCancel>();
    }
}
