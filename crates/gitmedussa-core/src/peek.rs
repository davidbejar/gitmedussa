//! The peek reader: a small background reader that answers "who co-authored this commit" for a
//! hover in the graph, without touching the details worker.

use crate::commit_object::CoAuthors;
use crate::details::Generation;
use crate::error::Result;
use crate::git::Repository;
use crate::oid::ObjectId;

/// How many answers the reader keeps, the least recently used going first.
pub const PEEK_CACHE_ENTRIES: usize = 256;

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

/// The handle of the peek reader.
pub struct PeekReader {}

impl PeekReader {
    /// A reader that opens its repository with `open` on its own thread and sends every answer to
    /// `sink`, which returns `false` when nobody listens any more. Starts nothing.
    pub fn new(
        open: impl FnMut() -> Result<Repository> + Send + 'static,
        sink: impl FnMut(PeekEvent) -> bool + Send + 'static,
    ) -> PeekReader {
        let _ = (open, sink);
        PeekReader {}
    }

    /// Asks for the co-authors of `commit`; returns the request's generation. Returns at once.
    pub fn request(&self, commit: ObjectId) -> Generation {
        let _ = commit;
        0
    }

    /// Supersedes the current request without a new one (the pointer left the row).
    pub fn supersede(&self) -> Generation {
        0
    }

    /// The generation of the latest request (0 before the first).
    pub fn generation(&self) -> Generation {
        0
    }

    /// True once the thread has been started (by the first request).
    pub fn is_started(&self) -> bool {
        false
    }
}

/// The most heap bytes the kept answers may hold together (names and emails). An answer larger
/// than half of it is not kept.
pub const PEEK_CACHE_MAX_BYTES: usize = 256 * 1024;

/// The repository as the peek reader uses it.
fn for_peeks(repo: Repository) -> Repository {
    repo
}

/// The last answers, the most recently used first, bounded by count and by bytes.
#[derive(Default)]
struct Cache {}

impl Cache {
    fn get(&mut self, commit: &ObjectId) -> Option<CoAuthors> {
        let _ = commit;
        None
    }

    fn put(&mut self, commit: ObjectId, answer: CoAuthors) {
        let _ = (commit, answer);
    }

    fn len(&self) -> usize {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit_object::CoAuthor;
    use crate::git::RunOrigin;
    use crate::test_support::{make_repo, TempDir};
    use crate::Git;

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
