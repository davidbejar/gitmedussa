//! The peek reader: a small background reader that answers "who co-authored this commit" for a
//! hover in the graph, without touching the details worker.
//!
//! The details worker has one slot: a hover asking it would cancel the selected commit's
//! details. The peek reader is a second, smaller worker with its own `git cat-file --batch`
//! ([`ObjectReader`]) that answers one question: the co-authors of one commit
//! ([`CommitObject::co_authors`]).
//!
//! - **Lazy.** No thread, no repository handle and no `git` process exist until the first
//!   [`PeekReader::request`]: opening a repository, and so the start, cost nothing here.
//! - **Newest wins.** Each request gets the next [`Generation`] and takes the place of the one
//!   before that has not started; a read in flight is cancelled when it has stalled for
//!   [`STALLED_READ_AFTER`] (a healthy read, about 0.1 ms, is left to finish). An answer found
//!   stale before it is sent is not sent; one that slips out is dropped by the receiver, which
//!   compares generations. [`PeekReader::supersede`]: the pointer left, nothing is wanted.
//! - **Never blocks a frame.** Requests go through a mutex-guarded slot and a condition
//!   variable; answers go to a sink closure on the reader's thread (a channel send), like the
//!   details worker's.
//! - **Cache.** The last [`PEEK_CACHE_ENTRIES`] answers, least recently used going first, and at
//!   most [`PEEK_CACHE_MAX_BYTES`] of names and emails. Only answers read from a commit are kept:
//!   a commit never changes, so they never need invalidating, also when the repository changes.
//!   An absent answer is not kept: the next request reads again.
//! - **Failure.** A repository that does not open is absent; the next request opens again. A
//!   read that fails because its `git` died (or could not start) is tried once more on a fresh
//!   process ([`ObjectReader`] starts one by itself after a failure); if that fails too, the
//!   answer is absent, and the next request starts afresh. A missing object, or one that is not
//!   a commit, is absent at once. A `git` that goes silent is stopped by the watchdog as a
//!   refresh's would be ([`RunOrigin::Refresh`]): a hover never asks the user anything. That
//!   holds for the reads only: the runs of the opener itself are watched under the origin of
//!   the [`Git`](crate::Git) it uses (see [`PeekReader::new`]).
//! - **Closing.** Dropping the [`PeekReader`] sets a flag, cancels the read in flight and wakes
//!   the thread: it never waits. The thread then drops its reader (which closes its `cat-file`,
//!   up to 200 ms there) and, last, the sink: a receiver whose channel disconnects knows the
//!   thread and its process are gone. The owner (the repository's tab) drops it with the tab.
//! - **A panic** (a bug) ends that request only: nothing is answered, the reader and the
//!   repository are dropped and the next request starts them afresh.

use std::collections::VecDeque;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::commit_object::{CoAuthors, CommitObject};
use crate::details::{Generation, STALLED_READ_AFTER, read_commit};
use crate::error::{Error, Result};
use crate::git::{ObjectCancel, ObjectReader, Repository, RunOrigin};
use crate::oid::ObjectId;

/// How many answers the reader keeps, the least recently used going first.
pub const PEEK_CACHE_ENTRIES: usize = 256;

/// The most heap bytes the kept answers may hold together (names and emails). An answer larger
/// than half of it is not kept.
pub const PEEK_CACHE_MAX_BYTES: usize = 256 * 1024;

/// What the reader answers for one commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeekAnswer {
    /// The commit was read: whoever its message names as co-authors.
    CoAuthors(CoAuthors),
    /// No answer: the repository did not open, the repository has no such commit, or Git failed
    /// to read it (also after one restart of its process). A later request asks again.
    Absent,
}

/// An answer and the request it answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeekEvent {
    /// The generation of the request: an answer whose generation is not the latest one asked for
    /// is stale.
    pub generation: Generation,
    /// The commit asked about.
    pub commit: ObjectId,
    /// The answer.
    pub answer: PeekAnswer,
}

type Opener = Box<dyn FnMut() -> Result<Repository> + Send>;
type Sink = Box<dyn FnMut(PeekEvent) -> bool + Send>;

/// Where a request is handed from the caller's thread to the reader's.
struct Inbox {
    /// The generation of the latest request (or supersede).
    latest: Generation,
    /// The latest request, if the thread has not taken it yet.
    pending: Option<(Generation, ObjectId)>,
    /// The handle is gone: the thread ends.
    shutdown: bool,
    /// Stops the read in flight: on shutdown, and when a newer request finds it stalled.
    cancel: Option<ObjectCancel>,
}

struct Shared {
    inbox: Mutex<Inbox>,
    wake: Condvar,
    /// Test hooks: the next read panics; the origin of the repository the reader opened.
    #[cfg(test)]
    hooks: TestHooks,
}

#[cfg(test)]
#[derive(Default)]
struct TestHooks {
    panic_next_read: std::sync::atomic::AtomicBool,
    opened_origin: Mutex<Option<RunOrigin>>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inbox> {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_current(&self, generation: Generation) -> bool {
        let inbox = self.lock();
        inbox.latest == generation && !inbox.shutdown
    }
}

/// What the thread is started with, until it is started.
struct Launch {
    open: Opener,
    sink: Sink,
}

/// The handle of the peek reader. See the module documentation.
pub struct PeekReader {
    shared: Arc<Shared>,
    launch: Mutex<Option<Launch>>,
}

impl PeekReader {
    /// A reader that opens its repository with `open` on its own thread (called again by the next
    /// request if it failed) and sends every answer to `sink`, which returns `false` when nobody
    /// listens any more. Starts nothing: the thread starts with the first request.
    ///
    /// The reader makes the repository `open` returns run as a refresh, but the runs `open`
    /// makes itself are watched under the origin of its own [`Git`](crate::Git), and a drop of
    /// the reader cannot stop them. So that a hover never asks the user anything, `open` should
    /// use a `git` already checked (not [`Git::start`](crate::Git::start), whose `git --version`
    /// is always the user's) with [`Git::with_origin`](crate::Git::with_origin)`(RunOrigin::Refresh)`.
    pub fn new(
        open: impl FnMut() -> Result<Repository> + Send + 'static,
        sink: impl FnMut(PeekEvent) -> bool + Send + 'static,
    ) -> PeekReader {
        PeekReader {
            shared: Arc::new(Shared {
                inbox: Mutex::new(Inbox {
                    latest: 0,
                    pending: None,
                    shutdown: false,
                    cancel: None,
                }),
                wake: Condvar::new(),
                #[cfg(test)]
                hooks: TestHooks::default(),
            }),
            launch: Mutex::new(Some(Launch {
                open: Box::new(open),
                sink: Box::new(sink),
            })),
        }
    }

    /// Asks for the co-authors of `commit`; returns the request's generation. It is answered by
    /// one [`PeekEvent`] unless a newer request or a supersede comes first. Returns at once.
    pub fn request(&self, commit: ObjectId) -> Generation {
        let generation = {
            let mut inbox = self.shared.lock();
            let generation = next(&mut inbox);
            inbox.pending = Some((generation, commit));
            generation
        };
        self.start_thread();
        self.shared.wake.notify_one();
        generation
    }

    /// Supersedes the current request without a new one (the pointer left the row): nothing
    /// asked before is answered any more. Returns the new generation, at once.
    pub fn supersede(&self) -> Generation {
        let mut inbox = self.shared.lock();
        let generation = next(&mut inbox);
        inbox.pending = None;
        generation
    }

    /// The generation of the latest request (0 before the first).
    pub fn generation(&self) -> Generation {
        self.shared.lock().latest
    }

    /// True once the thread has been started (by the first request).
    pub fn is_started(&self) -> bool {
        self.launch
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_none()
    }

    fn start_thread(&self) {
        let mut launch = self.launch.lock().unwrap_or_else(|e| e.into_inner());
        let Some(Launch { open, sink }) = launch.take() else {
            return;
        };
        let shared = Arc::clone(&self.shared);
        let spawned = std::thread::Builder::new()
            .name("commit-peek".into())
            .spawn(move || serve(shared, open, sink));
        // A failed spawn took the closures with it: the hover shows nothing, the quiet failure.
        let _ = spawned;
    }
}

/// Makes the next generation the latest; a read in flight for an older one is cancelled if it
/// has stalled. Under the lock, so the read it can hit is always an older one.
fn next(inbox: &mut Inbox) -> Generation {
    inbox.latest += 1;
    if let Some(cancel) = &inbox.cancel {
        cancel.cancel_if_stalled(STALLED_READ_AFTER);
    }
    inbox.latest
}

impl Drop for PeekReader {
    /// Tells the thread to end and stops its read. Never waits.
    fn drop(&mut self) {
        let cancel = {
            let mut inbox = self.shared.lock();
            inbox.shutdown = true;
            inbox.pending = None;
            inbox.cancel.take()
        };
        self.shared.wake.notify_all();
        if let Some(cancel) = cancel {
            cancel.cancel();
        }
    }
}

/// The repository as the peek reader uses it: its runs are a refresh's, which the watchdog stops
/// when they go silent instead of asking the user.
fn for_peeks(repo: Repository) -> Repository {
    repo.with_origin(RunOrigin::Refresh)
}

/// The thread: waits for requests and answers them until it is shut down or the sink refuses.
fn serve(shared: Arc<Shared>, open: Opener, sink: Sink) {
    let mut worker = Worker {
        shared,
        open,
        reader: None,
        sink,
        alive: true,
        cache: Cache::default(),
    };
    while worker.alive {
        let next = {
            let mut inbox = worker.shared.lock();
            loop {
                if inbox.shutdown {
                    break None;
                }
                if let Some(next) = inbox.pending.take() {
                    break Some(next);
                }
                inbox = worker
                    .shared
                    .wake
                    .wait(inbox)
                    .unwrap_or_else(|e| e.into_inner());
            }
        };
        let Some((generation, commit)) = next else {
            break;
        };
        let ran = panic::catch_unwind(AssertUnwindSafe(|| worker.answer(generation, commit)));
        if ran.is_err() {
            worker.shared.lock().cancel = None;
            worker.reader = None;
        }
    }
    // The reader first (its `git` is closed), the sink last.
    let Worker { reader, sink, .. } = worker;
    drop(reader);
    drop(sink);
}

struct Worker {
    shared: Arc<Shared>,
    open: Opener,
    reader: Option<ObjectReader>,
    sink: Sink,
    /// False once the sink refused an event.
    alive: bool,
    cache: Cache,
}

impl Worker {
    fn answer(&mut self, generation: Generation, commit: ObjectId) {
        if let Some(known) = self.cache.get(&commit) {
            self.send(generation, commit, PeekAnswer::CoAuthors(known));
            return;
        }
        let answer = match self.read(generation, commit) {
            Some(Ok(object)) => {
                let co_authors = object.co_authors();
                self.cache.put(commit, co_authors.clone());
                PeekAnswer::CoAuthors(co_authors)
            }
            Some(Err(_)) => PeekAnswer::Absent,
            None => return,
        };
        self.send(generation, commit, answer);
    }

    /// Reads the commit, trying once more on a fresh process if its `git` failed. `None` when the
    /// request is no longer current or was cancelled.
    fn read(&mut self, generation: Generation, commit: ObjectId) -> Option<Result<CommitObject>> {
        let first = self.read_once(generation, commit)?;
        match first {
            Err(Error::GitFailed { .. } | Error::GitIo { .. }) => {
                self.read_once(generation, commit)
            }
            other => Some(other),
        }
    }

    fn read_once(
        &mut self,
        generation: Generation,
        commit: ObjectId,
    ) -> Option<Result<CommitObject>> {
        if self.reader.is_none() {
            let repo = match (self.open)() {
                Ok(repo) => for_peeks(repo),
                Err(error) => return Some(Err(error)),
            };
            #[cfg(test)]
            {
                *self
                    .shared
                    .hooks
                    .opened_origin
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(repo.git().origin());
            }
            let reader = ObjectReader::new(&repo);
            self.shared.lock().cancel = Some(reader.canceller());
            self.reader = Some(reader);
        }
        let ticket = {
            let inbox = self.shared.lock();
            if inbox.latest != generation || inbox.shutdown {
                return None;
            }
            inbox.cancel.as_ref()?.ticket()
        };
        #[cfg(test)]
        {
            let panics = self
                .shared
                .hooks
                .panic_next_read
                .swap(false, std::sync::atomic::Ordering::SeqCst);
            assert!(!panics, "a peek read panics (test hook)");
        }
        let reader = self.reader.as_mut()?;
        reader.set_ticket(ticket);
        let read = read_commit(reader, commit);
        if matches!(read, Err(Error::Cancelled { .. })) || !self.shared.is_current(generation) {
            return None;
        }
        Some(read)
    }

    /// Sends an answer if its request is still the latest.
    fn send(&mut self, generation: Generation, commit: ObjectId, answer: PeekAnswer) {
        if !self.shared.is_current(generation) {
            return;
        }
        let event = PeekEvent {
            generation,
            commit,
            answer,
        };
        if !(self.sink)(event) {
            self.alive = false;
        }
    }
}

/// The heap bytes of an answer: its names and emails.
fn heap_bytes(answer: &CoAuthors) -> usize {
    match answer {
        CoAuthors::Known(people) => {
            people.capacity() * std::mem::size_of::<crate::commit_object::CoAuthor>()
                + people
                    .iter()
                    .map(|p| p.name.capacity() + p.email.as_ref().map_or(0, String::capacity))
                    .sum::<usize>()
        }
        CoAuthors::MessageTruncated => 0,
    }
}

/// The last answers, the most recently used first, bounded by count and by bytes.
#[derive(Default)]
struct Cache {
    entries: VecDeque<(ObjectId, CoAuthors, usize)>,
    bytes: usize,
}

impl Cache {
    fn get(&mut self, commit: &ObjectId) -> Option<CoAuthors> {
        let at = self.entries.iter().position(|(id, ..)| id == commit)?;
        let entry = self.entries.remove(at)?;
        let answer = entry.1.clone();
        self.entries.push_front(entry);
        Some(answer)
    }

    fn put(&mut self, commit: ObjectId, answer: CoAuthors) {
        let bytes = heap_bytes(&answer);
        if bytes > PEEK_CACHE_MAX_BYTES / 2 {
            return;
        }
        if let Some(at) = self.entries.iter().position(|(id, ..)| *id == commit)
            && let Some((.., old)) = self.entries.remove(at)
        {
            self.bytes -= old;
        }
        self.entries.push_front((commit, answer, bytes));
        self.bytes += bytes;
        while self.entries.len() > PEEK_CACHE_ENTRIES || self.bytes > PEEK_CACHE_MAX_BYTES {
            match self.entries.pop_back() {
                Some((.., old)) => self.bytes -= old,
                None => break,
            }
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Git;
    use crate::commit_object::CoAuthor;
    use crate::git::RunOrigin;
    use crate::test_support::{TempDir, git, make_repo};
    use std::sync::atomic::Ordering;
    use std::sync::mpsc;
    use std::time::Duration;

    /// A reader on a repository of one commit, its answers on a channel; the commit.
    fn reader_on(dir: &TempDir) -> (PeekReader, mpsc::Receiver<PeekEvent>, ObjectId) {
        let root = make_repo(&dir.path().join("r"), 1);
        let head = ObjectId::from_hex(&git(&root, ["rev-parse", "HEAD"])).unwrap();
        let (tx, rx) = mpsc::channel();
        let reader = PeekReader::new(
            move || Git::start(None)?.open(&root),
            move |event| tx.send(event).is_ok(),
        );
        (reader, rx, head)
    }

    #[test]
    fn the_repository_the_reader_opens_runs_git_as_a_refresh_does() {
        let dir = TempDir::new("peek-opened-origin");
        let (reader, rx, head) = reader_on(&dir);
        reader.request(head);
        rx.recv_timeout(Duration::from_secs(60)).expect("an answer");
        let origin = *reader.shared.hooks.opened_origin.lock().unwrap();
        assert_eq!(origin, Some(RunOrigin::Refresh));
    }

    #[test]
    fn a_panic_answers_nothing_and_the_next_request_is_answered() {
        let dir = TempDir::new("peek-panic");
        let (reader, rx, head) = reader_on(&dir);
        reader
            .shared
            .hooks
            .panic_next_read
            .store(true, Ordering::SeqCst);
        reader.request(head);
        // The next request comes only once the first is being read: made sooner, on a busy
        // machine, it replaced the first and took the panic itself, and nothing was answered.
        let end = std::time::Instant::now() + Duration::from_secs(60);
        while reader.shared.hooks.panic_next_read.load(Ordering::SeqCst) {
            assert!(std::time::Instant::now() < end, "the read never started");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            rx.recv_timeout(Duration::from_millis(500)).is_err(),
            "the request that panicked is not answered"
        );
        let generation = reader.request(head);
        let event = rx.recv_timeout(Duration::from_secs(60)).expect("answered");
        assert_eq!(event.generation, generation);
        assert!(matches!(event.answer, PeekAnswer::CoAuthors(_)));
    }

    fn id(n: u32) -> ObjectId {
        let mut bytes = [0u8; 20];
        bytes[..4].copy_from_slice(&n.to_be_bytes());
        ObjectId::from_bytes(bytes)
    }

    fn named(name: &str) -> CoAuthors {
        CoAuthors::Known(vec![CoAuthor {
            name: name.into(),
            email: None,
        }])
    }

    #[test]
    fn the_cache_answers_what_was_put_and_nothing_else() {
        let mut cache = Cache::default();
        cache.put(id(1), named("one"));
        assert_eq!(cache.get(&id(1)), Some(named("one")));
        assert_eq!(cache.get(&id(2)), None);
    }

    #[test]
    fn the_cache_keeps_the_last_256_answers_and_drops_the_least_recently_used() {
        let mut cache = Cache::default();
        for n in 0..PEEK_CACHE_ENTRIES as u32 {
            cache.put(id(n), CoAuthors::Known(Vec::new()));
        }
        assert!(
            cache.get(&id(0)).is_some(),
            "used again: now the most recent"
        );
        cache.put(id(1000), CoAuthors::MessageTruncated);
        assert_eq!(cache.len(), PEEK_CACHE_ENTRIES);
        assert!(cache.get(&id(0)).is_some());
        assert!(cache.get(&id(1)).is_none(), "the least recently used went");
        assert_eq!(cache.get(&id(1000)), Some(CoAuthors::MessageTruncated));
    }

    #[test]
    fn the_cache_is_bounded_by_bytes_too() {
        let mut cache = Cache::default();
        let big = "n".repeat(PEEK_CACHE_MAX_BYTES / 3);
        for n in 0..5 {
            cache.put(id(n), named(&big));
        }
        assert!(cache.len() <= 3, "{} kept", cache.len());
        assert!(cache.get(&id(4)).is_some(), "the newest is kept");
        let huge = "n".repeat(PEEK_CACHE_MAX_BYTES / 2 + 1);
        cache.put(id(9), named(&huge));
        assert!(cache.get(&id(9)).is_none(), "too large to keep");
    }

    #[test]
    fn putting_a_commit_again_replaces_its_answer() {
        let mut cache = Cache::default();
        cache.put(id(1), named("a"));
        cache.put(id(1), named("b"));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&id(1)), Some(named("b")));
    }

    /// A hover is no question of the user's: a `git` that goes silent under it is stopped, as a
    /// refresh's would be, and never raises "Git is not answering".
    #[test]
    fn the_reader_runs_git_as_a_refresh_does() {
        let dir = TempDir::new("peek-origin");
        let root = make_repo(&dir.path().join("r"), 1);
        let repo = Git::start(None).unwrap().open(&root).unwrap();
        assert_eq!(repo.git().origin(), RunOrigin::User);
        assert_eq!(for_peeks(repo).git().origin(), RunOrigin::Refresh);
    }
}
