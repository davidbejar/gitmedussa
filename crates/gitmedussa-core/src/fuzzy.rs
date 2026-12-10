//! Fuzzy matching and ranking for the finder (and any list a person filters by typing).
//!
//! The scoring is done by the `nucleo-matcher` crate, but nothing outside this module names it:
//! a [`FuzzyMatcher`] takes a query and [`Candidate`]s and returns [`Hit`]s, so the crate can be
//! replaced without touching the overlay.
//!
//! # Rules
//!
//! - **Smart case.** A query word in lower case matches any case; a query word with an upper-case
//!   letter must match that case. Normalisation is on, one way: `e` finds `é`, but `é` does not
//!   find `e`.
//! - **Words.** A query is split on white space; every word must match, each on its own, and the
//!   scores add up. `open repo` finds `Open repository…`.
//! - **Kinds.** [`MatchKind::Name`] (branches, tags, stashes) and [`MatchKind::Path`] (files)
//!   give a bonus to a match that starts a segment after `/`, `-`, `_` or `.`. For a path the file
//!   name counts twice: when every query word also matches inside the file name, that match is
//!   added to the score and is the one highlighted. [`MatchKind::Words`] (repository names,
//!   command titles) rewards word starts.
//! - **Order.** Candidates are ranked by `tier` (lower first), then score (higher first), then the
//!   caller's `order` (for example recency, lower first), then the shorter text, then the
//!   position in the list. The result never changes between keystrokes for equal candidates.
//! - **Empty query.** Every candidate matches, in `tier`, `order`, list-position order, with no
//!   positions.
//!
//! # Cost
//!
//! One matcher holds all its buffers, so scoring a candidate allocates nothing once it is warm.
//! The top N of a long list is found with a partial selection, not a full sort, and the match
//! positions are worked out only for those N.
//!
//! ```
//! use gitmedussa_core::fuzzy::{Candidate, FuzzyMatcher, MatchKind};
//!
//! let names = ["origin/main", "feature/offline-sync", "v1.4.0-rc.1"];
//! let candidates: Vec<_> = names
//!     .iter()
//!     .enumerate()
//!     .map(|(i, n)| Candidate::new(n, MatchKind::Name).with_order(i as u32))
//!     .collect();
//! let mut matcher = FuzzyMatcher::new();
//! matcher.set_query("sync");
//! let hits = matcher.top(&candidates, 50);
//! assert_eq!(hits[0].index, 1);
//! assert_eq!(hits[0].positions, vec![16, 17, 18, 19]);
//! ```

use std::ops::Range;

/// How a candidate's text is matched. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    /// A branch, tag or stash name such as `feature/offline-sync`.
    Name,
    /// A file path such as `crates/gitmedussa/src/main_window.rs`; the file name counts more.
    Path,
    /// A repository name with its folder, or a command title: word starts count.
    Words,
}

/// One thing to match: its text and how it ranks. Cheap to build: it borrows the text.
#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    /// The text the query is matched against.
    pub text: &'a str,
    /// How the text is matched.
    pub kind: MatchKind,
    /// The caller's order among equal scores (for example recency): lower comes first.
    pub order: u32,
    /// A rank class: a lower tier always comes before a higher one, whatever the score. A
    /// greyed-out command is tier 1, a usable one tier 0.
    pub tier: u8,
    /// The group the overlay shows the candidate under (see [`FuzzyMatcher::top_by_group`]).
    pub group: u8,
}

impl<'a> Candidate<'a> {
    /// A candidate with order 0, tier 0 and group 0.
    pub fn new(text: &'a str, kind: MatchKind) -> Self {
        Self {
            text,
            kind,
            order: 0,
            tier: 0,
            group: 0,
        }
    }

    /// Sets [`Candidate::order`].
    pub fn with_order(mut self, order: u32) -> Self {
        self.order = order;
        self
    }

    /// Sets [`Candidate::tier`].
    pub fn with_tier(mut self, tier: u8) -> Self {
        self.tier = tier;
        self
    }

    /// Sets [`Candidate::group`].
    pub fn with_group(mut self, group: u8) -> Self {
        self.group = group;
        self
    }
}

/// A matching candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The candidate's position in the slice that was ranked.
    pub index: usize,
    /// The match score; higher is better. 0 for an empty query.
    pub score: u32,
    /// The matched characters, as character (not byte) indices into the text, ascending and
    /// without repeats. See [`byte_ranges`]. Empty for an empty query.
    pub positions: Vec<u32>,
}

/// The hits of one group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupHits {
    /// The group.
    pub group: u8,
    /// How many candidates of the group match: the count shown beside the group's title.
    pub total: usize,
    /// The best matches of the group, best first, at most the limit asked for.
    pub hits: Vec<Hit>,
}

/// Turns match positions (character indices) into byte ranges of `text`, joining neighbours, so
/// that a view can style the matched runs.
pub fn byte_ranges(text: &str, positions: &[u32]) -> Vec<Range<usize>> {
    let _ = (text, positions);
    Vec::new()
}

/// The fuzzy matcher: set a query, then score or rank candidates. Holds every buffer it needs.
pub struct FuzzyMatcher {}

impl Default for FuzzyMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FuzzyMatcher {
    /// A matcher with an empty query. Allocates its buffers (about 135 KB): keep it.
    pub fn new() -> Self {
        Self {}
    }

    /// Sets the query. Call once per keystroke, not per candidate.
    pub fn set_query(&mut self, query: &str) {
        let _ = query;
    }

    /// True when the query has no word: everything matches.
    pub fn is_empty_query(&self) -> bool {
        true
    }

    /// The score of one candidate, or `None` when it does not match. Allocates nothing once warm.
    pub fn score(&mut self, candidate: &Candidate<'_>) -> Option<u32> {
        let _ = candidate;
        None
    }

    /// The score and, appended to `positions` (cleared first), the matched characters.
    pub fn positions(
        &mut self,
        candidate: &Candidate<'_>,
        positions: &mut Vec<u32>,
    ) -> Option<u32> {
        let _ = (candidate, positions);
        None
    }

    /// The best `limit` matches over all candidates, best first.
    pub fn top(&mut self, candidates: &[Candidate<'_>], limit: usize) -> Vec<Hit> {
        let _ = (candidates, limit);
        Vec::new()
    }

    /// The best `limit_per_group` matches of every group that has a match, groups in ascending
    /// order of their number, each with the count of all its matches.
    pub fn top_by_group(
        &mut self,
        candidates: &[Candidate<'_>],
        limit_per_group: usize,
    ) -> Vec<GroupHits> {
        let _ = (candidates, limit_per_group);
        Vec::new()
    }
}

#[cfg(test)]
mod tests;
