//! The counts already known, by the two commit ids they were counted for.
//!
//! How far a branch is from its upstream depends only on the two commits: an object id names its
//! content, parents included, so the same two ids always give the same counts. The cache keeps
//! the counts of the pairs the latest listing showed and forgets every other pair when a listing
//! arrives, so it never holds more pairs than the repository has branches with an upstream, and
//! never more than [`CACHE_PAIRS`]. It lives in memory only, for one open repository.

use std::collections::{HashMap, HashSet};

use super::AheadBehind;
use crate::oid::ObjectId;

/// A branch tip and the tip of its upstream.
pub(crate) type Pair = (ObjectId, ObjectId);

/// The most pairs the cache holds: about 56 bytes each, so at most about 230 KB. A repository
/// with more branches that track a remote branch counts the pairs past it on every refresh.
pub(crate) const CACHE_PAIRS: usize = 4096;

/// The counts of the pairs counted so far.
#[derive(Debug, Default)]
pub(crate) struct PairCache {
    counts: HashMap<Pair, AheadBehind>,
}

impl PairCache {
    /// The counts of `pair`, when they were counted.
    pub(crate) fn get(&self, pair: &Pair) -> Option<AheadBehind> {
        let _ = pair;
        None
    }

    /// Keeps the counts of `pair`. Past [`CACHE_PAIRS`] a new pair is not kept.
    pub(crate) fn insert(&mut self, pair: Pair, counts: AheadBehind) {
        let _ = (pair, counts);
    }

    /// Forgets every pair that is not in `live` (the pairs of the latest listing).
    pub(crate) fn retain(&mut self, live: &HashSet<Pair>) {
        let _ = live;
    }

    /// How many pairs are kept.
    pub(crate) fn len(&self) -> usize {
        self.counts.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_hex(&format!("{n:02x}").repeat(20)).unwrap()
    }

    fn counts(ahead: u32, behind: u32) -> AheadBehind {
        AheadBehind { ahead, behind }
    }

    #[test]
    fn a_pair_counted_once_is_known_and_a_moved_tip_is_another_pair() {
        let mut cache = PairCache::default();
        assert_eq!(cache.get(&(id(1), id(2))), None);
        cache.insert((id(1), id(2)), counts(3, 4));
        assert_eq!(cache.get(&(id(1), id(2))), Some(counts(3, 4)));
        // Either tip moved: not the same pair.
        assert_eq!(cache.get(&(id(1), id(3))), None);
        assert_eq!(cache.get(&(id(3), id(2))), None);
        // The order of the two ids matters.
        assert_eq!(cache.get(&(id(2), id(1))), None);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn a_listing_keeps_only_its_own_pairs() {
        let mut cache = PairCache::default();
        cache.insert((id(1), id(2)), counts(1, 0));
        cache.insert((id(3), id(4)), counts(0, 1));
        let live: HashSet<Pair> = [(id(3), id(4)), (id(5), id(6))].into();
        cache.retain(&live);
        assert_eq!(cache.get(&(id(1), id(2))), None);
        assert_eq!(cache.get(&(id(3), id(4))), Some(counts(0, 1)));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn the_cache_never_holds_more_than_its_bound() {
        let mut cache = PairCache::default();
        let pair = |n: usize| {
            let hex = format!("{n:040x}");
            (ObjectId::from_hex(&hex).unwrap(), id(0xee))
        };
        for n in 0..CACHE_PAIRS {
            cache.insert(pair(n), counts(1, 1));
        }
        assert_eq!(cache.len(), CACHE_PAIRS);
        cache.insert(pair(CACHE_PAIRS), counts(1, 1));
        assert_eq!(
            cache.len(),
            CACHE_PAIRS,
            "a new pair past the bound is not kept"
        );
        assert_eq!(cache.get(&pair(CACHE_PAIRS)), None);
        // A pair already kept is still updated.
        cache.insert(pair(0), counts(7, 7));
        assert_eq!(cache.get(&pair(0)), Some(counts(7, 7)));
    }
}
