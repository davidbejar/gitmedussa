//! The cheap listing and what it settles without counting.
//!
//! One `for-each-ref` over `refs/heads` and `refs/remotes` gives every branch's tip, its upstream
//! and the tip of every ref listed, so the tip of an upstream in those folders too. From it alone:
//! a branch whose tip is its upstream's tip is 0 ahead and 0 behind; a pair already counted comes
//! from the cache; an upstream missing from those folders is gone. Everything else is left to
//! count, in the order of the listing.

use std::collections::{HashMap, HashSet};

use super::cache::{Pair, PairCache};
use super::{UpstreamState, COMMAND, HEADS};
use crate::error::{Error, Result};
use crate::git::{RefName, BATCH_BYTES};
use crate::oid::ObjectId;

const REMOTES: &str = "refs/remotes/";

/// One line of the cheap listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ListedRef {
    /// The full ref name, as Git printed it.
    pub(crate) name: Vec<u8>,
    /// What it points at.
    pub(crate) id: ObjectId,
    /// The full name of its upstream, empty when it has none.
    pub(crate) upstream: Vec<u8>,
}

/// The cheap listing: every local and remote-tracking branch, in Git's order.
#[derive(Debug, Default)]
pub(crate) struct Listing {
    pub(crate) refs: Vec<ListedRef>,
}

/// Parses `refname NUL objectname NUL upstream` per line.
pub(crate) fn parse_listing(output: &[u8]) -> Result<Listing> {
    let mut listing = Listing::default();
    for line in output.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split(|&b| b == 0);
        let (Some(name), Some(id), Some(upstream), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(Error::malformed_output(
                COMMAND,
                "a line without its three fields",
            ));
        };
        let id = std::str::from_utf8(id)
            .ok()
            .and_then(|hex| ObjectId::from_hex(hex).ok())
            .ok_or_else(|| Error::malformed_output(COMMAND, "an object id that is not one"))?;
        listing.refs.push(ListedRef {
            name: name.to_vec(),
            id,
            upstream: upstream.to_vec(),
        });
    }
    Ok(listing)
}

/// A branch left to count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pending {
    /// The local branch name, without `refs/heads/`.
    pub(crate) branch: String,
    /// The full branch name.
    pub(crate) name: RefName,
    /// The full upstream name, when it is a local or remote-tracking branch: asked for in the
    /// same run, so that its tip is known with the counts.
    pub(crate) upstream: Option<RefName>,
    /// The two tips the listing showed, when both are known: the counts are kept for them.
    pub(crate) pair: Option<Pair>,
}

impl Pending {
    /// How many names it adds to a run, at most.
    pub(crate) fn names(&self) -> usize {
        1 + usize::from(self.upstream.is_some())
    }

    /// How many bytes of names it adds to a run, at most.
    pub(crate) fn bytes(&self) -> usize {
        self.name.as_str().len() + self.upstream.as_ref().map_or(0, |u| u.as_str().len())
    }
}

/// What the listing settled, and what is left to count.
#[derive(Debug, Default)]
pub(crate) struct Planned {
    /// Every local branch with an upstream; the ones left to count are
    /// [`UpstreamState::NotCounted`].
    pub(crate) states: HashMap<String, UpstreamState>,
    /// The branches left to count, in the order of the listing.
    pub(crate) pending: Vec<Pending>,
    /// Every pair of tips the listing showed: the pairs the cache keeps.
    pub(crate) live: HashSet<Pair>,
}

/// Settles what the listing can settle, with the counts of `cache`.
///
/// A branch whose name is not UTF-8, or that is not a ref name gitMedussa would put on a command
/// line, or whose names do not fit in one run, is not counted: a name changed to be shown is never
/// given back to Git.
pub(crate) fn plan(listing: &Listing, cache: &PairCache) -> Planned {
    let tips: HashMap<&[u8], ObjectId> = listing
        .refs
        .iter()
        .map(|r| (r.name.as_slice(), r.id))
        .collect();
    let mut planned = Planned::default();
    for listed in &listing.refs {
        let Some(short) = listed.name.strip_prefix(HEADS.as_bytes()) else {
            continue;
        };
        if listed.upstream.is_empty() {
            continue;
        }
        let branch = String::from_utf8_lossy(short).into_owned();
        let upstream = listed.upstream.as_slice();
        let in_listed_folders =
            upstream.starts_with(HEADS.as_bytes()) || upstream.starts_with(REMOTES.as_bytes());
        let upstream_tip = tips.get(upstream).copied();
        if in_listed_folders && upstream_tip.is_none() {
            planned.states.insert(branch, UpstreamState::Gone);
            continue;
        }
        let pair = upstream_tip.map(|tip| (listed.id, tip));
        if let Some(pair) = pair {
            planned.live.insert(pair);
            let known = if pair.0 == pair.1 {
                Some(super::AheadBehind {
                    ahead: 0,
                    behind: 0,
                })
            } else {
                cache.get(&pair)
            };
            if let Some(counts) = known {
                planned.states.insert(branch, UpstreamState::Counts(counts));
                continue;
            }
        }
        planned
            .states
            .insert(branch.clone(), UpstreamState::NotCounted);
        if let Some(pending) = pending(branch, &listed.name, upstream, in_listed_folders, pair) {
            planned.pending.push(pending);
        }
    }
    planned
}

/// The branch to count, when its names can go to Git as they are and fit in one run.
fn pending(
    branch: String,
    name: &[u8],
    upstream: &[u8],
    in_listed_folders: bool,
    pair: Option<Pair>,
) -> Option<Pending> {
    let name = RefName::new(std::str::from_utf8(name).ok()?)?;
    // The upstream is named in the run only from the two folders the run takes; elsewhere it is
    // counted without its tip, and the counts are not kept. The listing could give that tip only
    // by listing more folders, and the batch only by taking names from other folders; neither
    // is widened for this rare set-up (a fetch refspec that maps outside `refs/remotes`), so
    // such a branch's counts go blank on each refresh until its batch is in again.
    let upstream = if in_listed_folders {
        Some(RefName::new(std::str::from_utf8(upstream).ok()?)?)
    } else {
        // Its name never goes on the command line, but a name Git would not print is no upstream
        // gitMedussa can trust either.
        std::str::from_utf8(upstream).ok()?;
        None
    };
    let pending = Pending {
        pair: pair.filter(|_| upstream.is_some()),
        branch,
        name,
        upstream,
    };
    (pending.bytes() <= BATCH_BYTES).then_some(pending)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::AheadBehind;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_hex(&format!("{n:02x}").repeat(20)).unwrap()
    }

    fn hex(n: u8) -> String {
        format!("{n:02x}").repeat(20)
    }

    fn line(name: &str, n: u8, upstream: &str) -> Vec<u8> {
        format!("{name}\0{}\0{upstream}\n", hex(n)).into_bytes()
    }

    fn listing(lines: &[Vec<u8>]) -> Listing {
        parse_listing(&lines.concat()).unwrap()
    }

    fn counts(ahead: u32, behind: u32) -> UpstreamState {
        UpstreamState::Counts(AheadBehind { ahead, behind })
    }

    #[test]
    fn the_listing_gives_name_tip_and_upstream_per_ref() {
        let out = [
            line("refs/heads/main", 1, "refs/remotes/origin/main"),
            line("refs/heads/lonely", 2, ""),
            line("refs/remotes/origin/main", 3, ""),
        ]
        .concat();
        let listing = parse_listing(&out).unwrap();
        assert_eq!(
            listing.refs,
            [
                ListedRef {
                    name: b"refs/heads/main".to_vec(),
                    id: id(1),
                    upstream: b"refs/remotes/origin/main".to_vec(),
                },
                ListedRef {
                    name: b"refs/heads/lonely".to_vec(),
                    id: id(2),
                    upstream: Vec::new(),
                },
                ListedRef {
                    name: b"refs/remotes/origin/main".to_vec(),
                    id: id(3),
                    upstream: Vec::new(),
                },
            ]
        );
    }

    #[test]
    fn a_listing_line_that_is_not_understood_is_unreadable_output() {
        for out in [
            &b"refs/heads/a\0x\n"[..],
            b"refs/heads/a\0nothex\0\n",
            b"a\0b\0c\0d\n",
        ] {
            let e = parse_listing(out).unwrap_err();
            assert!(matches!(e, Error::MalformedOutput { .. }), "{out:?}: {e:?}");
        }
    }

    #[test]
    fn equal_tips_and_known_pairs_need_no_count_and_the_rest_waits_in_listing_order() {
        let l = listing(&[
            line("refs/heads/same", 1, "refs/remotes/origin/same"),
            line("refs/heads/known", 2, "refs/remotes/origin/known"),
            line("refs/heads/moved", 4, "refs/remotes/origin/moved"),
            line("refs/heads/apart", 6, "refs/remotes/origin/apart"),
            line("refs/heads/lonely", 8, ""),
            line("refs/remotes/origin/apart", 7, ""),
            line("refs/remotes/origin/known", 3, ""),
            line("refs/remotes/origin/moved", 5, ""),
            line("refs/remotes/origin/same", 1, ""),
        ]);
        let mut cache = PairCache::default();
        cache.insert(
            (id(2), id(3)),
            AheadBehind {
                ahead: 4,
                behind: 5,
            },
        );
        let p = plan(&l, &cache);
        assert_eq!(p.states.get("same"), Some(&counts(0, 0)));
        assert_eq!(p.states.get("known"), Some(&counts(4, 5)));
        assert_eq!(p.states.get("moved"), Some(&UpstreamState::NotCounted));
        assert_eq!(p.states.get("apart"), Some(&UpstreamState::NotCounted));
        assert_eq!(p.states.get("lonely"), None);
        assert_eq!(p.states.len(), 4);
        let pending: Vec<_> = p.pending.iter().map(|p| p.branch.as_str()).collect();
        assert_eq!(pending, ["moved", "apart"]);
        let moved = &p.pending[0];
        assert_eq!(moved.name.as_str(), "refs/heads/moved");
        assert_eq!(
            moved.upstream.as_ref().map(RefName::as_str),
            Some("refs/remotes/origin/moved")
        );
        assert_eq!(moved.pair, Some((id(4), id(5))));
        let live: HashSet<Pair> = [
            (id(1), id(1)),
            (id(2), id(3)),
            (id(4), id(5)),
            (id(6), id(7)),
        ]
        .into();
        assert_eq!(p.live, live);
    }

    #[test]
    fn an_upstream_missing_from_the_listed_folders_is_gone_and_one_outside_them_is_counted() {
        let l = listing(&[
            line("refs/heads/old", 1, "refs/remotes/origin/old"),
            line("refs/heads/deleted", 1, "refs/heads/nowhere"),
            line("refs/heads/local", 1, "refs/heads/old"),
            line("refs/heads/tagged", 1, "refs/tags/v1"),
        ]);
        let p = plan(&l, &PairCache::default());
        assert_eq!(p.states.get("old"), Some(&UpstreamState::Gone));
        assert_eq!(p.states.get("deleted"), Some(&UpstreamState::Gone));
        // A local branch as upstream: its tip is known, and equal.
        assert_eq!(p.states.get("local"), Some(&counts(0, 0)));
        // Outside the two folders: counted, with no tip to keep the counts for.
        assert_eq!(p.states.get("tagged"), Some(&UpstreamState::NotCounted));
        assert_eq!(p.pending.len(), 1);
        assert_eq!(p.pending[0].branch, "tagged");
        assert_eq!(p.pending[0].upstream, None);
        assert_eq!(p.pending[0].pair, None);
    }

    #[test]
    fn a_name_that_cannot_go_back_to_git_is_shown_not_counted_and_never_asked_for() {
        let mut bytes = b"refs/heads/caf\xe9".to_vec();
        bytes.extend_from_slice(b"\0");
        bytes.extend_from_slice(hex(1).as_bytes());
        bytes.extend_from_slice(b"\0refs/remotes/origin/x\n");
        let long = format!("refs/heads/{}", "l".repeat(BATCH_BYTES));
        let l = listing(&[
            bytes,
            line("refs/heads/a b", 1, "refs/remotes/origin/x"),
            line("refs/heads/a*", 1, "refs/remotes/origin/x"),
            line(&long, 1, "refs/remotes/origin/x"),
            line("refs/heads/fine", 1, "refs/remotes/origin/x"),
            line("refs/remotes/origin/x", 2, ""),
        ]);
        let p = plan(&l, &PairCache::default());
        // The name not in UTF-8 is shown with a replacement character.
        assert_eq!(
            p.states.get("caf\u{fffd}"),
            Some(&UpstreamState::NotCounted)
        );
        assert_eq!(p.states.get("a b"), Some(&UpstreamState::NotCounted));
        assert_eq!(p.states.get("a*"), Some(&UpstreamState::NotCounted));
        assert_eq!(
            p.states.get(&long["refs/heads/".len()..]),
            Some(&UpstreamState::NotCounted)
        );
        let pending: Vec<_> = p.pending.iter().map(|p| p.branch.as_str()).collect();
        assert_eq!(pending, ["fine"]);
    }

    #[test]
    fn an_upstream_whose_name_is_not_utf8_is_not_counted() {
        let mut bytes = b"refs/heads/x\0".to_vec();
        bytes.extend_from_slice(hex(1).as_bytes());
        bytes.extend_from_slice(b"\0refs/remotes/origin/caf\xe9\n");
        bytes.extend_from_slice(b"refs/remotes/origin/caf\xe9\0");
        bytes.extend_from_slice(hex(2).as_bytes());
        bytes.extend_from_slice(b"\0\n");
        let p = plan(&parse_listing(&bytes).unwrap(), &PairCache::default());
        assert_eq!(p.states.get("x"), Some(&UpstreamState::NotCounted));
        assert!(p.pending.is_empty());
    }
}
