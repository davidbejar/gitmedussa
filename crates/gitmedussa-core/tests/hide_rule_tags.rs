//! Hiding and soloing with tags (DES-0161, DES-0162): which refs keep their commits in the graph,
//! which labels are drawn, and when what a Solo did to the tags ends. The rule on generated
//! histories is in `visible_rows.rs`; its oracle asks [`HiddenRefs::is_off`] which refs count, and
//! the model at the end of this file checks that answer.

mod common;

use common::Rng;
use gitmedussa_core::{
    CommitBatchBuilder, CommitStore, CommitTable, CommitView, GitRef, HiddenRefs, ObjectId,
    RefKind, VisibleRows,
};
use std::collections::BTreeSet;

fn oid(n: u8) -> ObjectId {
    let mut bytes = [0; 20];
    bytes[0] = n;
    bytes[19] = 1;
    ObjectId::from_bytes(bytes)
}

fn git_ref(kind: RefKind, name: &str, target: u8) -> GitRef {
    GitRef {
        kind,
        name: name.into(),
        target: oid(target),
        is_checked_out: false,
    }
}

fn local(name: &str, target: u8) -> GitRef {
    git_ref(RefKind::LocalBranch, name, target)
}

fn remote(name: &str, target: u8) -> GitRef {
    git_ref(RefKind::RemoteBranch, name, target)
}

fn tag(name: &str, target: u8) -> GitRef {
    git_ref(RefKind::Tag, name, target)
}

fn checked_out(name: &str, target: u8) -> GitRef {
    GitRef {
        is_checked_out: true,
        ..local(name, target)
    }
}

/// Four lines that start at the root, commit `n` at row `n`:
///
/// ```text
/// row 0  feature
/// row 1  main
/// row 2  a release line, tag v1
/// row 3  another release line, tag v2
/// row 4  a line no ref reaches
/// row 5  root
/// ```
const LINES: &[&[u8]] = &[&[5], &[5], &[5], &[5], &[5], &[]];

fn lines(refs: &[GitRef]) -> CommitTable {
    let mut table = CommitTable::new();
    let mut builder = CommitBatchBuilder::new();
    for (n, parents) in LINES.iter().enumerate() {
        let parents: Vec<ObjectId> = parents.iter().map(|&p| oid(p)).collect();
        builder.push(CommitView {
            id: oid(n as u8),
            parents: &parents,
            author_name: "Ada",
            author_email: "ada@example.org",
            author_time: 0,
            author_utc_offset_minutes: 0,
            subject: "A commit",
        });
    }
    table.append(builder.take_batch());
    table.set_refs(refs.to_vec());
    table
}

/// feature, main (checked out), v1, v2.
fn refs() -> Vec<GitRef> {
    vec![
        local("feature", 0),
        checked_out("main", 1),
        tag("v1", 2),
        tag("v2", 3),
    ]
}

/// The table rows shown of [`LINES`] with `refs`.
fn rows(refs: &[GitRef], hidden: &HiddenRefs) -> Vec<u32> {
    let index = VisibleRows::build(&lines(refs), hidden);
    (0..index.len())
        .filter_map(|k| index.table_row(k))
        .collect()
}

/// The names of the labels drawn on table row `row` of [`LINES`] with `refs`.
fn labels(refs: &[GitRef], hidden: &HiddenRefs, row: u32) -> Vec<String> {
    let index = VisibleRows::build(&lines(refs), hidden);
    let shown = index.shown_row(row).expect("the row is shown");
    index.labels(shown).iter().map(|r| r.name.clone()).collect()
}

fn hidden_tags(hidden: &HiddenRefs) -> Vec<&str> {
    hidden.hidden_tags().collect()
}

#[test]
fn tags_can_be_hidden_and_head_and_stashes_cannot() {
    let mut hidden = HiddenRefs::new();
    for r in [local("main", 1), remote("origin/main", 1), tag("v1", 2)] {
        assert!(HiddenRefs::can_hide_ref(&r), "{}", r.name);
    }
    for r in [
        git_ref(RefKind::Head, "HEAD", 1),
        git_ref(RefKind::Stash, "stash@{0}", 1),
    ] {
        assert!(!HiddenRefs::can_hide_ref(&r), "{}", r.name);
        assert!(!hidden.hide(&r));
        assert!(!hidden.solo_ref(&refs(), &r));
        assert!(!hidden.show(&r));
        assert!(!hidden.is_off(&r));
    }
    assert!(hidden.is_empty());
}

#[test]
fn a_hidden_tag_keeps_no_commits_and_its_label_is_not_drawn() {
    let refs = refs();
    let mut hidden = HiddenRefs::new();
    assert!(hidden.hide(&refs[2]));
    assert!(!hidden.hide(&refs[2]), "hidden already");
    assert!(hidden.contains(&refs[2]) && hidden.is_off(&refs[2]));
    assert_eq!(rows(&refs, &hidden), [0, 1, 3, 5], "v1's line is gone");

    // On a commit that stays, only the label goes.
    let mut refs = refs;
    refs.push(tag("on-main", 1));
    let mut hidden = HiddenRefs::new();
    hidden.hide(&refs[4]);
    assert_eq!(rows(&refs, &hidden), [0, 1, 2, 3, 5]);
    assert_eq!(labels(&refs, &hidden, 1), ["main"]);

    assert!(hidden.show(&refs[4]));
    assert!(!hidden.show(&refs[4]), "shown already");
    assert!(hidden.is_empty());
}

#[test]
fn a_hidden_tag_is_not_among_the_hidden_branches() {
    let refs = refs();
    let mut hidden = HiddenRefs::new();
    hidden.hide(&refs[2]);
    assert_eq!(hidden.len(), 0, "no branch is hidden");
    assert_eq!(hidden.iter().count(), 0);
    assert!(!hidden.is_empty(), "but something is");
    assert_eq!(hidden_tags(&hidden), ["v1"]);
    // A branch and a tag of one name are two refs.
    hidden.hide(&local("v1", 0));
    hidden.hide(&remote("z", 0));
    assert_eq!(hidden.len(), 2);
    assert_eq!(
        hidden.iter().collect::<Vec<_>>(),
        [(RefKind::LocalBranch, "v1"), (RefKind::RemoteBranch, "z")]
    );
    assert_eq!(hidden_tags(&hidden), ["v1"]);
    hidden.show(&local("v1", 0));
    assert_eq!(hidden_tags(&hidden), ["v1"]);
}

#[test]
fn the_calls_for_branches_still_refuse_a_tag() {
    let refs = refs();
    let mut hidden = HiddenRefs::new();
    assert!(!HiddenRefs::can_hide(&refs[2]));
    assert!(!hidden.insert(&refs[2]));
    assert!(!hidden.solo(&refs, &refs[2]));
    assert!(hidden.is_empty());
    hidden.hide(&refs[2]);
    assert!(!hidden.remove(&refs[2]));
    assert!(hidden.contains(&refs[2]));
}

#[test]
fn solo_of_a_branch_turns_every_tag_off() {
    let refs = refs();
    let mut hidden = HiddenRefs::new();
    assert!(hidden.solo(&refs, &refs[0]));
    // The feature, and main because it is HEAD.
    assert_eq!(rows(&refs, &hidden), [0, 1, 5]);
    for tag in &refs[2..] {
        assert!(hidden.is_off(tag), "{}", tag.name);
        assert!(!hidden.contains(tag), "{} is not hidden itself", tag.name);
    }
    assert_eq!(hidden.len(), 1, "main");
    assert_eq!(hidden_tags(&hidden), [""; 0]);
    let mut same = HiddenRefs::new();
    assert!(same.solo_ref(&refs, &refs[0]));
    assert_eq!(same, hidden, "the call that takes tags too does the same");
}

#[test]
fn a_tag_turned_off_by_a_solo_keeps_its_label_where_the_commit_stays() {
    let mut refs = refs();
    refs.push(tag("on-feature", 0));
    let mut hidden = HiddenRefs::new();
    // Hidden by hand before: a Solo starts afresh, for tags as for branches.
    hidden.hide(&refs[4]);
    hidden.solo(&refs, &refs[0]);
    assert_eq!(labels(&refs, &hidden, 0), ["feature", "on-feature"]);
}

#[test]
fn solo_of_a_tag_shows_its_commits_and_heads() {
    let refs = refs();
    let mut hidden = HiddenRefs::new();
    assert!(hidden.solo_ref(&refs, &refs[2]));
    assert!(!hidden.solo_ref(&refs, &refs[2]), "again changes nothing");
    assert_eq!(rows(&refs, &hidden), [1, 2, 5]);
    assert!(!hidden.is_off(&refs[2]));
    assert!(hidden.is_off(&refs[3]), "the other tag");
    assert!(hidden.contains(&refs[0]) && hidden.contains(&refs[1]));
    assert_eq!(labels(&refs, &hidden, 2), ["v1"]);
    // The tag moves: it is known by its name.
    let moved = tag("v1", 3);
    assert!(!hidden.is_off(&moved));
}

#[test]
fn a_detached_head_and_the_stashes_stay_whatever_is_soloed() {
    let refs = vec![
        local("feature", 0),
        git_ref(RefKind::Head, "HEAD", 1),
        tag("v1", 2),
        git_ref(RefKind::Stash, "stash@{0}", 3),
    ];
    for keep in [&refs[0], &refs[2]] {
        let mut hidden = HiddenRefs::new();
        // A branch to hide, so that the Solo of the feature hides something.
        let mut all = refs.clone();
        all.push(local("other", 4));
        hidden.solo_ref(&all, keep);
        let kept = u32::from(keep.target.as_bytes()[0]);
        let mut want = vec![1, 3, 5, kept];
        want.sort_unstable();
        assert_eq!(rows(&all, &hidden), want, "solo of {}", keep.name);
    }
}

#[test]
fn a_tag_can_be_shown_and_hidden_again_while_a_branch_is_soloed() {
    let refs = refs();
    let mut hidden = HiddenRefs::new();
    hidden.solo(&refs, &refs[0]);
    assert!(hidden.show(&refs[2]));
    assert!(!hidden.show(&refs[2]), "shown already");
    assert!(!hidden.is_off(&refs[2]) && hidden.is_off(&refs[3]));
    assert_eq!(rows(&refs, &hidden), [0, 1, 2, 5]);
    // Hidden by hand: off, and without its label.
    assert!(hidden.hide(&refs[2]));
    assert!(hidden.contains(&refs[2]) && hidden.is_off(&refs[2]));
    assert_eq!(rows(&refs, &hidden), [0, 1, 5]);
    // Shown again: a source, not merely back to off.
    assert!(hidden.show(&refs[2]));
    assert_eq!(rows(&refs, &hidden), [0, 1, 2, 5]);
}

#[test]
fn a_tag_made_after_a_solo_is_off_and_a_branch_made_after_it_is_shown() {
    let mut refs = refs();
    let mut hidden = HiddenRefs::new();
    hidden.solo(&refs, &refs[0]);
    refs.push(tag("later", 4));
    assert!(hidden.is_off(&refs[4]));
    assert_eq!(rows(&refs, &hidden), [0, 1, 5]);
    // A hide by hand is no Solo: there a later tag keeps its commits.
    let mut by_hand = HiddenRefs::new();
    by_hand.insert(&refs[0]);
    assert!(!by_hand.is_off(&refs[4]));
    refs.push(local("later", 4));
    assert!(!hidden.is_off(&refs[5]));
    assert_eq!(rows(&refs, &hidden), [0, 1, 4, 5]);
}

#[test]
fn the_tags_come_back_with_the_last_hidden_ref() {
    let refs = refs();
    let soloed = {
        let mut hidden = HiddenRefs::new();
        hidden.solo(&refs, &refs[0]);
        hidden
    };
    // Each way the last hidden branch can go.
    let mut removed = soloed.clone();
    assert!(removed.remove(&refs[1]));
    let mut shown = soloed.clone();
    assert!(shown.show(&refs[1]));
    let mut cleared = soloed.clone();
    assert!(cleared.clear());
    let mut deleted = soloed.clone();
    assert!(deleted.retain_listed(&[refs[0].clone(), refs[2].clone()]));
    for hidden in [removed, shown, cleared, deleted] {
        assert!(hidden.is_empty());
        assert!(!hidden.is_off(&refs[2]));
        assert_eq!(hidden, HiddenRefs::new());
    }
    // A tag hidden by hand is something hidden: the others stay off until it goes too.
    let mut hidden = soloed;
    hidden.hide(&refs[2]);
    hidden.show(&refs[1]);
    assert!(!hidden.is_empty() && hidden.is_off(&refs[3]));
    hidden.show(&refs[2]);
    assert_eq!(hidden, HiddenRefs::new());
}

#[test]
fn solo_of_the_only_branch_hides_nothing() {
    let refs = vec![checked_out("main", 1), tag("v1", 2)];
    let mut hidden = HiddenRefs::new();
    assert!(!hidden.solo(&refs, &refs[0]));
    assert!(hidden.is_empty() && !hidden.is_off(&refs[1]));
    // And it shows the branch and the tag when they were hidden.
    hidden.hide(&refs[0]);
    hidden.hide(&refs[1]);
    assert!(hidden.solo(&refs, &refs[0]));
    assert!(hidden.is_empty());
}

#[test]
fn a_solo_after_the_others_were_hidden_by_hand_is_a_change() {
    let refs = refs();
    let mut hidden = HiddenRefs::new();
    hidden.insert(&refs[1]);
    assert_eq!(rows(&refs, &hidden), [0, 1, 2, 3, 5]);
    assert!(hidden.solo(&refs, &refs[0]), "the tags go off");
    assert_eq!(rows(&refs, &hidden), [0, 1, 5]);
}

#[test]
fn deleted_tags_are_forgotten_and_listed_ones_kept() {
    let mut refs = refs();
    let mut hidden = HiddenRefs::new();
    hidden.hide(&refs[2]);
    hidden.hide(&refs[3]);
    assert!(!hidden.retain_listed(&refs));
    assert_eq!(hidden_tags(&hidden), ["v1", "v2"]);
    let v2 = refs.pop().unwrap();
    assert!(hidden.retain_listed(&refs));
    assert_eq!(hidden_tags(&hidden), ["v1"]);
    assert!(!hidden.is_off(&v2), "made again, it is shown");

    // A soloed tag that is deleted: made again it is one of the tags made later.
    refs.push(v2.clone());
    hidden.solo_ref(&refs, &v2);
    assert!(!hidden.retain_listed(&refs));
    refs.pop();
    assert!(hidden.retain_listed(&refs));
    assert!(hidden.is_off(&v2));
}

/// What the rule says of each ref of a fixed list, written out ref by ref: nothing is worked out
/// from a flag when it is asked, as [`HiddenRefs`] does.
#[derive(Clone, Default, PartialEq)]
struct Model {
    /// The refs hidden themselves, by their place in the list.
    hidden: BTreeSet<usize>,
    /// The tags a Solo turned off, those not in the repository now included.
    off: BTreeSet<usize>,
    /// A Solo is in force: a tag that is made, or made again, is off.
    solo: bool,
}

impl Model {
    fn settle(&mut self) {
        if self.hidden.is_empty() {
            self.off.clear();
            self.solo = false;
        }
    }

    fn hide(&mut self, k: usize, is_tag: bool) -> bool {
        if self.solo && is_tag {
            self.off.insert(k);
        }
        self.hidden.insert(k)
    }

    fn show(&mut self, k: usize) -> bool {
        let (hidden, off) = (self.hidden.remove(&k), self.off.remove(&k));
        self.settle();
        hidden || off
    }

    fn solo(&mut self, all: &[GitRef], listed: &BTreeSet<usize>, keep: usize) -> bool {
        let before = self.clone();
        let is_tag = |k: usize| all[k].kind == RefKind::Tag;
        let is_branch =
            |k: usize| matches!(all[k].kind, RefKind::LocalBranch | RefKind::RemoteBranch);
        self.hidden = listed
            .iter()
            .copied()
            .filter(|&k| is_branch(k) && k != keep)
            .collect();
        self.off = (0..all.len()).filter(|&k| is_tag(k) && k != keep).collect();
        self.solo = true;
        self.settle();
        *self != before
    }

    fn forget_unlisted(&mut self, all: &[GitRef], listed: &BTreeSet<usize>) -> bool {
        let mut forgot = false;
        for k in (0..all.len()).filter(|k| !listed.contains(k)) {
            forgot |= self.hidden.remove(&k);
            if self.solo && all[k].kind == RefKind::Tag {
                forgot |= self.off.insert(k);
            }
        }
        self.settle();
        forgot
    }
}

#[test]
fn any_order_of_hide_show_solo_and_deletion_agrees_with_a_model_of_each_ref() {
    // One name as a local branch, a remote branch and a tag, and refs that cannot be hidden.
    let all = vec![
        checked_out("main", 1),
        local("v1", 0),
        local("z", 2),
        remote("v1", 0),
        remote("origin/main", 1),
        tag("v1", 2),
        tag("v2", 3),
        tag("a", 4),
        tag("main", 1),
        git_ref(RefKind::Head, "HEAD", 1),
        git_ref(RefKind::Stash, "stash@{0}", 3),
    ];
    let can_hide = |k: usize| k < 9;
    for seed in 0..300u64 {
        let mut rng = Rng::new(9_000 + seed);
        let mut hidden = HiddenRefs::new();
        let mut model = Model::default();
        let mut listed: BTreeSet<usize> = (0..all.len()).collect();
        for step in 0..40 {
            let at = format!("seed {seed}, step {step}");
            let k = rng.below(all.len());
            let r = &all[k];
            let (got, want) = match rng.below(20) {
                0..8 => (
                    hidden.hide(r),
                    can_hide(k) && model.hide(k, r.kind == RefKind::Tag),
                ),
                8..14 => (hidden.show(r), model.show(k)),
                14..17 if listed.contains(&k) => {
                    let refs: Vec<GitRef> = listed.iter().map(|&k| all[k].clone()).collect();
                    (
                        hidden.solo_ref(&refs, r),
                        can_hide(k) && model.solo(&all, &listed, k),
                    )
                }
                17 => {
                    let want = !model.hidden.is_empty();
                    model.hidden.clear();
                    model.settle();
                    (hidden.clear(), want)
                }
                _ => {
                    listed = (0..all.len()).filter(|_| rng.chance(800)).collect();
                    let refs: Vec<GitRef> = listed.iter().map(|&k| all[k].clone()).collect();
                    (
                        hidden.retain_listed(&refs),
                        model.forget_unlisted(&all, &listed),
                    )
                }
            };
            assert_eq!(got, want, "{at}: what the call said");
            for (k, r) in all.iter().enumerate() {
                let is_hidden = model.hidden.contains(&k);
                assert_eq!(
                    hidden.contains(r),
                    is_hidden,
                    "{at}: {:?} {}",
                    r.kind,
                    r.name
                );
                let is_off = is_hidden || model.off.contains(&k);
                assert_eq!(hidden.is_off(r), is_off, "{at}: {:?} {}", r.kind, r.name);
            }
            let names = |tags: bool| -> BTreeSet<(RefKind, &str)> {
                model
                    .hidden
                    .iter()
                    .map(|&k| (all[k].kind, all[k].name.as_str()))
                    .filter(|(kind, _)| (*kind == RefKind::Tag) == tags)
                    .collect()
            };
            assert_eq!(hidden.is_empty(), model.hidden.is_empty(), "{at}");
            assert_eq!(hidden.len(), names(false).len(), "{at}");
            assert!(hidden.iter().eq(names(false)), "{at}");
            assert!(
                hidden.hidden_tags().eq(names(true).iter().map(|(_, n)| *n)),
                "{at}"
            );
        }
    }
}
