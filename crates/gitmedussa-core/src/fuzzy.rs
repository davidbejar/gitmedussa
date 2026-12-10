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

use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization};
use nucleo_matcher::{Config, Matcher, Utf32Str};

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
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut wanted = positions.iter().copied().peekable();
    for (index, (start, c)) in text.char_indices().enumerate() {
        match wanted.peek() {
            None => break,
            Some(&next) if next as usize == index => {
                wanted.next();
                let end = start + c.len_utf8();
                match ranges.last_mut() {
                    Some(last) if last.end == start => last.end = end,
                    _ => ranges.push(start..end),
                }
            }
            Some(_) => {}
        }
    }
    ranges
}

/// The sort key of a match: smaller is better. The derived order compares the fields in turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    tier: u8,
    /// `u32::MAX - score`, so that a higher score sorts first.
    inverse_score: u32,
    order: u32,
    len: u32,
    index: u32,
}

/// The fuzzy matcher: set a query, then score or rank candidates. Holds every buffer it needs.
pub struct FuzzyMatcher {
    matcher: Matcher,
    /// One atom per word of the query.
    atoms: Vec<Atom>,
    /// The candidate as characters, when it is not plain ASCII.
    chars: Vec<char>,
    /// Scratch for the match positions inside a path's file name.
    name_positions: Vec<u32>,
    /// Scratch for [`FuzzyMatcher::top`] and [`FuzzyMatcher::top_by_group`]: one bucket per group.
    buckets: Vec<Vec<Key>>,
}

impl Default for FuzzyMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FuzzyMatcher {
    /// A matcher with an empty query. Allocates its buffers (about 135 KB): keep it.
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            atoms: Vec::new(),
            chars: Vec::new(),
            name_positions: Vec::new(),
            buckets: Vec::new(),
        }
    }

    /// Sets the query. Call once per keystroke, not per candidate.
    pub fn set_query(&mut self, query: &str) {
        self.atoms.clear();
        self.atoms.extend(query.split_whitespace().map(|word| {
            Atom::new(
                word,
                CaseMatching::Smart,
                Normalization::Smart,
                AtomKind::Fuzzy,
                false,
            )
        }));
    }

    /// True when the query has no word: everything matches.
    pub fn is_empty_query(&self) -> bool {
        self.atoms.is_empty()
    }

    /// The score of one candidate, or `None` when it does not match. Allocates nothing once warm.
    pub fn score(&mut self, candidate: &Candidate<'_>) -> Option<u32> {
        self.run(candidate, None)
    }

    /// The score and, in `positions` (cleared first), the matched characters.
    pub fn positions(
        &mut self,
        candidate: &Candidate<'_>,
        positions: &mut Vec<u32>,
    ) -> Option<u32> {
        positions.clear();
        let score = self.run(candidate, Some(positions));
        if score.is_none() {
            positions.clear();
        }
        score
    }

    /// The best `limit` matches over all candidates, best first.
    pub fn top(&mut self, candidates: &[Candidate<'_>], limit: usize) -> Vec<Hit> {
        self.collect(candidates, false);
        let mut bucket = std::mem::take(&mut self.buckets[0]);
        let hits = self.finish(candidates, &mut bucket, limit);
        self.buckets[0] = bucket;
        hits
    }

    /// The best `limit_per_group` matches of every group that has a match, groups in ascending
    /// order of their number, each with the count of all its matches.
    pub fn top_by_group(
        &mut self,
        candidates: &[Candidate<'_>],
        limit_per_group: usize,
    ) -> Vec<GroupHits> {
        self.collect(candidates, true);
        let mut out = Vec::new();
        for group in 0..self.buckets.len() {
            if self.buckets[group].is_empty() {
                continue;
            }
            let mut bucket = std::mem::take(&mut self.buckets[group]);
            let total = bucket.len();
            let hits = self.finish(candidates, &mut bucket, limit_per_group);
            self.buckets[group] = bucket;
            out.push(GroupHits {
                group: group as u8,
                total,
                hits,
            });
        }
        out
    }

    /// Scores every candidate into the buckets (one bucket, or one per group).
    fn collect(&mut self, candidates: &[Candidate<'_>], by_group: bool) {
        let wanted = if by_group {
            candidates
                .iter()
                .map(|c| c.group as usize + 1)
                .max()
                .unwrap_or(1)
        } else {
            1
        };
        if self.buckets.len() < wanted {
            self.buckets.resize_with(wanted, Vec::new);
        }
        for bucket in &mut self.buckets {
            bucket.clear();
        }
        let empty = self.atoms.is_empty();
        for (index, candidate) in candidates.iter().enumerate() {
            let Some(score) = self.run(candidate, None) else {
                continue;
            };
            let key = Key {
                tier: candidate.tier,
                inverse_score: u32::MAX - score,
                order: candidate.order,
                // An empty query keeps the caller's order: the length does not take part.
                len: if empty {
                    0
                } else {
                    candidate.text.len() as u32
                },
                index: index as u32,
            };
            let bucket = if by_group {
                candidate.group as usize
            } else {
                0
            };
            self.buckets[bucket].push(key);
        }
    }

    /// The best `limit` keys of a bucket, best first, with their positions.
    fn finish(
        &mut self,
        candidates: &[Candidate<'_>],
        keys: &mut Vec<Key>,
        limit: usize,
    ) -> Vec<Hit> {
        if limit < keys.len() {
            if limit == 0 {
                return Vec::new();
            }
            keys.select_nth_unstable(limit - 1);
            keys.truncate(limit);
        }
        keys.sort_unstable();
        keys.iter()
            .map(|key| {
                let mut positions = Vec::new();
                let candidate = &candidates[key.index as usize];
                if !self.atoms.is_empty() {
                    self.run(candidate, Some(&mut positions));
                }
                Hit {
                    index: key.index as usize,
                    score: u32::MAX - key.inverse_score,
                    positions,
                }
            })
            .collect()
    }

    /// Matches one candidate; with `out`, the matched characters are pushed onto it, ascending.
    fn run(&mut self, candidate: &Candidate<'_>, mut out: Option<&mut Vec<u32>>) -> Option<u32> {
        if self.atoms.is_empty() {
            return Some(0);
        }
        self.matcher.config = match candidate.kind {
            MatchKind::Words => Config::DEFAULT,
            MatchKind::Name | MatchKind::Path => Config::DEFAULT.match_paths(),
        };
        let text = candidate.text;
        let haystack = Utf32Str::new(text, &mut self.chars);
        let start = out.as_ref().map_or(0, |o| o.len());
        let mut total = 0u32;
        for atom in &self.atoms {
            let score = match out.as_deref_mut() {
                Some(out) => atom.indices(haystack, &mut self.matcher, out),
                None => atom.score(haystack, &mut self.matcher),
            };
            let Some(score) = score else {
                if let Some(out) = out {
                    out.truncate(start);
                }
                return None;
            };
            total += u32::from(score);
        }
        if candidate.kind == MatchKind::Path {
            if let Some(slash) = text.rfind(['/', '\\']) {
                total += file_name_bonus(
                    &mut self.matcher,
                    &self.atoms,
                    &mut self.name_positions,
                    haystack,
                    (text, slash),
                    out.as_deref_mut().map(|out| (out, start)),
                );
            }
        }
        if let Some(out) = out {
            out[start..].sort_unstable();
            let mut kept = start;
            for i in start..out.len() {
                if kept == start || out[i] != out[kept - 1] {
                    out[kept] = out[i];
                    kept += 1;
                }
            }
            out.truncate(kept);
        }
        Some(total)
    }
}

/// For a path: when every query word also matches inside the file name (the text after the last
/// separator, at byte `slash`), the score of that match, to be added to the path's. With `out`
/// (the positions and where this candidate's own start), they become those of the file name.
fn file_name_bonus(
    matcher: &mut Matcher,
    atoms: &[Atom],
    scratch: &mut Vec<u32>,
    haystack: Utf32Str<'_>,
    (text, slash): (&str, usize),
    out: Option<(&mut Vec<u32>, usize)>,
) -> u32 {
    let first = if haystack.is_ascii() {
        slash + 1
    } else {
        text[..=slash].chars().count()
    };
    let name = haystack.slice(first..);
    scratch.clear();
    let mut total = 0u32;
    for atom in atoms {
        match atom.indices(name, matcher, scratch) {
            Some(score) => total += u32::from(score),
            None => return 0,
        }
    }
    if let Some((out, start)) = out {
        out.truncate(start);
        out.extend(scratch.iter().map(|p| p + first as u32));
    }
    total
}

#[cfg(test)]
mod tests;
