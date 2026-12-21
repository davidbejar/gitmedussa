//! The strings of a visible row, built once and kept for a few hundred rows, so that drawing a
//! frame again (a hover, a batch that arrived) builds no `String` for rows it has drawn before.
//!
//! A row never changes (GPUI rule L4, the store's contract), so an entry is valid for the whole
//! load, except for its date ("3 hours ago" ages) and its labels (a later `RefsKnown` replaces
//! them). The date is rebuilt when the minute changes; the labels are dropped with
//! [`TextCache::clear`] when refs are set again.

use super::columns::label_width;
use super::cut::{chars_fitting, cut_in_the_middle};
use super::text::{author_label, avatar_color, initials, relative_date};
use gitmedussa_core::{CommitView, GitRef, RefKind, RowIndex};
use gpui::SharedString;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// One label (branch, tag, ...) of a row, ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelText {
    /// The name as shown.
    pub name: SharedString,
    /// What kind of ref it is.
    pub kind: RefKind,
    /// Whether it is the branch that is checked out.
    pub checked_out: bool,
    /// The width its chip takes, estimated when the label was made.
    pub width: f32,
    /// How many characters `name` has, counted once.
    chars: usize,
    /// The last cut of `name` that [`LabelText::shown`] made.
    cut: CutMemo,
}

/// The name cut for one budget of characters, kept so that a chip drawn again at the same width
/// builds nothing. Two memos are always equal: it is no part of what a label is.
#[derive(Clone, Debug, Default)]
struct CutMemo(RefCell<Option<(usize, SharedString)>>);

impl PartialEq for CutMemo {
    fn eq(&self, _: &CutMemo) -> bool {
        true
    }
}

impl LabelText {
    /// Whether the chip is drawn filled and in bold: the checked-out branch and `HEAD`.
    pub fn is_filled(&self) -> bool {
        self.checked_out || self.kind == RefKind::Head
    }

    /// The number of characters the last cut was made for, if one was made.
    #[cfg(test)]
    pub(crate) fn cut_budget(&self) -> Option<usize> {
        self.cut.0.borrow().as_ref().map(|(budget, _)| *budget)
    }

    /// The text a chip `chip_width` wide draws: the whole name when it fits, else the name cut in
    /// the middle (DES-0159). The width is only estimated (no text is shaped, see
    /// [`chars_fitting`]). A name that fits is the name itself; a cut one is built once for each
    /// number of characters the chip has room for and then handed out again, so a frame drawn
    /// again at the same width builds nothing.
    pub fn shown(&self, chip_width: f32) -> SharedString {
        let budget = chars_fitting(chip_width, self.is_filled());
        if self.chars <= budget {
            return self.name.clone();
        }
        let mut memo = self.cut.0.borrow_mut();
        match &*memo {
            Some((made_for, text)) if *made_for == budget => text.clone(),
            _ => {
                let text = SharedString::from(cut_in_the_middle(&self.name, budget).into_owned());
                *memo = Some((budget, text.clone()));
                text
            }
        }
    }
}

/// The text of one commit row.
#[derive(Clone, Debug, PartialEq)]
pub struct RowText {
    /// The first line of the message.
    pub subject: SharedString,
    /// The author's name.
    pub author: SharedString,
    /// The author's initials, for the avatars.
    pub initials: SharedString,
    /// The author's avatar colour, `0xRRGGBB`.
    pub avatar: u32,
    /// "3 days ago".
    pub date: SharedString,
    /// The minute `date` was made for (seconds since 1970 divided by 60).
    pub date_minute: i64,
    /// The first seven hexadecimal digits of the id.
    pub sha: SharedString,
    /// The labels, the checked-out branch first.
    pub labels: Box<[LabelText]>,
    /// The widths of the labels, for fitting them in the label column.
    pub label_widths: Box<[f32]>,
    /// The row is a stash: drawn with a tiny snake, and without a chip for its stash entry.
    pub is_stash: bool,
    /// The `n` of the row's `stash@{n}`, as Git numbers it; 0 for a row that is no stash.
    pub stash_no: u32,
}

impl RowText {
    /// Builds the text of `commit`, with `labels`, as it reads at `now` (seconds since 1970).
    pub fn build(commit: &CommitView<'_>, labels: &[GitRef], now: i64) -> RowText {
        let identity = if commit.author_email.is_empty() {
            commit.author_name
        } else {
            commit.author_email
        };
        // A stash row is marked by its stash entry, which is no chip.
        let stash = labels.iter().find(|label| label.kind == RefKind::Stash);
        let is_stash = stash.is_some();
        let stash_no = stash.map_or(0, |label| stash_number(&label.name));
        let labels: Box<[LabelText]> = labels
            .iter()
            .filter(|label| label.kind != RefKind::Stash)
            .map(|label| LabelText {
                name: SharedString::from(label.name.clone()),
                kind: label.kind,
                checked_out: label.is_checked_out,
                width: label_width(
                    &label.name,
                    label.is_checked_out || label.kind == RefKind::Head,
                ),
                chars: label.name.chars().count(),
                cut: CutMemo::default(),
            })
            .collect();
        let author = author_label(commit.author_name, commit.author_email);
        RowText {
            subject: commit.subject.to_string().into(),
            author: author.to_string().into(),
            initials: initials(author).into(),
            avatar: avatar_color(identity),
            date: relative_date(now, commit.author_time).into(),
            date_minute: now.div_euclid(60),
            sha: commit.id.short_hex(7).to_string().into(),
            label_widths: labels.iter().map(|l| l.width).collect(),
            labels,
            is_stash,
            stash_no,
        }
    }
}

/// The `n` of a ref named `stash@{n}`; 0 for any other shape.
fn stash_number(name: &str) -> u32 {
    name.strip_prefix("stash@{")
        .and_then(|rest| rest.strip_suffix('}'))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// How many rows the cache keeps before it starts over.
pub const CACHE_ROWS: usize = 512;

/// The recently drawn rows' text.
#[derive(Default)]
pub struct TextCache {
    rows: HashMap<RowIndex, Rc<RowText>>,
}

impl TextCache {
    /// The text of `row`, built from `commit` and `labels` unless it is cached and its date is
    /// still right for `now`.
    pub fn get(
        &mut self,
        row: RowIndex,
        commit: &CommitView<'_>,
        labels: &[GitRef],
        now: i64,
    ) -> Rc<RowText> {
        let minute = now.div_euclid(60);
        if let Some(text) = self.rows.get(&row) {
            if text.date_minute == minute {
                return Rc::clone(text);
            }
        }
        if self.rows.len() >= CACHE_ROWS {
            self.rows.clear();
        }
        let text = Rc::new(RowText::build(commit, labels, now));
        self.rows.insert(row, Rc::clone(&text));
        text
    }

    /// Forgets everything (the refs changed, or another repository was opened).
    pub fn clear(&mut self) {
        self.rows.clear();
    }

    /// How many rows are kept.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// True when no row is kept.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::columns::label_width;
    use gitmedussa_core::ObjectId;

    const NOW: i64 = 1_800_000_000;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn commit<'a>(parents: &'a [ObjectId], subject: &'a str) -> CommitView<'a> {
        CommitView {
            id: id(0xab),
            parents,
            author_name: "Ada Lovelace",
            author_email: "ada@example.org",
            author_time: NOW - 3 * 86_400,
            author_utc_offset_minutes: 0,
            subject,
        }
    }

    fn branch(name: &str, checked_out: bool) -> GitRef {
        GitRef {
            kind: RefKind::LocalBranch,
            name: name.into(),
            target: id(0xab),
            is_checked_out: checked_out,
        }
    }

    #[test]
    fn a_row_has_its_subject_author_initials_sha_and_a_relative_date() {
        let text = RowText::build(&commit(&[], "Fix the thing"), &[], NOW);
        assert_eq!(&*text.subject, "Fix the thing");
        assert_eq!(&*text.author, "Ada Lovelace");
        assert_eq!(&*text.initials, "AL");
        assert_eq!(&*text.sha, "abababa");
        assert_eq!(&*text.date, "3 days ago");
        assert_eq!(text.date_minute, NOW / 60);
        assert_eq!(text.avatar, avatar_color("ada@example.org"));
    }

    #[test]
    fn a_stash_entry_marks_the_row_and_is_no_chip() {
        let stash = GitRef {
            kind: RefKind::Stash,
            name: "stash@{0}".into(),
            target: id(0xab),
            is_checked_out: false,
        };
        let text = RowText::build(
            &commit(&[], "WIP on main"),
            &[branch("main", true), stash],
            NOW,
        );
        assert!(text.is_stash);
        assert_eq!(text.labels.len(), 1);
        assert_eq!(&*text.labels[0].name, "main");
        assert_eq!(text.label_widths.len(), 1);
        let plain = RowText::build(&commit(&[], "x"), &[branch("main", true)], NOW);
        assert!(!plain.is_stash);
    }

    #[test]
    fn a_stash_row_knows_its_number() {
        let entry = |name: &str| GitRef {
            kind: RefKind::Stash,
            name: name.into(),
            target: id(0xab),
            is_checked_out: false,
        };
        for (name, n) in [("stash@{0}", 0), ("stash@{3}", 3), ("stash@{12}", 12)] {
            let text = RowText::build(&commit(&[], "WIP"), &[entry(name)], NOW);
            assert_eq!(text.stash_no, n, "{name}");
        }
        let plain = RowText::build(&commit(&[], "x"), &[branch("main", true)], NOW);
        assert_eq!(plain.stash_no, 0);
    }

    #[test]
    fn an_author_without_an_email_gets_a_colour_from_the_name() {
        let mut c = commit(&[], "x");
        c.author_email = "";
        assert_eq!(
            RowText::build(&c, &[], NOW).avatar,
            avatar_color("Ada Lovelace")
        );
    }

    #[test]
    fn an_author_without_a_name_is_shown_by_the_email() {
        let mut c = commit(&[], "x");
        c.author_name = "";
        c.author_email = "pages-bot@example.invalid";
        let text = RowText::build(&c, &[], NOW);
        assert_eq!(&*text.author, "pages-bot");
        assert_eq!(&*text.initials, "PA");
        c.author_email = "";
        let text = RowText::build(&c, &[], NOW);
        assert_eq!(&*text.author, "");
        assert_eq!(&*text.initials, "?");
    }

    #[test]
    fn labels_keep_their_order_kind_and_checked_out_flag() {
        let labels = [branch("main", true), branch("feature/x", false)];
        let text = RowText::build(&commit(&[], "x"), &labels, NOW);
        assert_eq!(text.labels.len(), 2);
        assert_eq!(&*text.labels[0].name, "main");
        assert!(text.labels[0].checked_out);
        assert_eq!(&*text.labels[1].name, "feature/x");
        assert_eq!(text.labels[1].kind, RefKind::LocalBranch);
        assert_eq!(text.label_widths.len(), 2);
        // "main" is the checked-out branch: a bold chip, sized for wider letters.
        assert_eq!(text.label_widths[0], label_width("main", true));
        assert!(text.label_widths[0] > label_width("main", false));
        assert_eq!(text.labels[1].width, label_width("feature/x", false));
    }

    fn long_label() -> LabelText {
        let text = RowText::build(
            &commit(&[], "x"),
            &[branch("origin/feature/selection-hide-solo", false)],
            NOW,
        );
        text.labels[0].clone()
    }

    #[test]
    fn a_label_that_fits_its_chip_shows_its_name_itself() {
        let label = long_label();
        let shown = label.shown(label.width + 200.);
        assert_eq!(&*shown, "origin/feature/selection-hide-solo");
        assert!(std::ptr::eq(shown.as_ptr(), label.name.as_ptr()), "no copy");
        let main = RowText::build(&commit(&[], "x"), &[branch("main", true)], NOW);
        let main = &main.labels[0];
        assert_eq!(&*main.shown(main.width), "main");
    }

    #[test]
    fn a_label_too_wide_for_its_chip_is_cut_in_the_middle_and_keeps_its_full_name() {
        let label = long_label();
        // Room for 17 characters.
        let shown = label.shown(17. * 6.4 + 18.);
        assert_eq!(&*shown, "origin/…hide-solo");
        assert_eq!(&*label.name, "origin/feature/selection-hide-solo");
        assert_eq!(label.chars, 34);
    }

    #[test]
    fn a_cut_is_built_once_for_a_budget_and_handed_out_again() {
        // A cut longer than 23 bytes lives on the heap (a shorter one is stored inline), so the
        // same address proves that the second draw built nothing.
        let name = "origin/feature/a-really-long-selection-hide-solo-name";
        let text = RowText::build(&commit(&[], "x"), &[branch(name, false)], NOW);
        let label = &text.labels[0];
        let width = 30. * 6.4 + 18.;
        let first = label.shown(width);
        assert_eq!(first.chars().count(), 30);
        let again = label.shown(width);
        assert!(std::ptr::eq(first.as_ptr(), again.as_ptr()), "same text");
        // A width a few points off that leaves the same room is the same cut.
        let near = label.shown(width + 2.);
        assert!(std::ptr::eq(first.as_ptr(), near.as_ptr()));
        // A width with another room is another cut, and the memo follows it.
        let wider = label.shown(32. * 6.4 + 18.);
        assert_eq!(wider.chars().count(), 32);
        assert_eq!(&*label.shown(width), &*first);
    }

    #[test]
    fn the_chip_of_the_checked_out_branch_is_bold_and_is_cut_for_wider_letters() {
        let name = "origin/feature/selection-hide-solo";
        let plain = RowText::build(&commit(&[], "x"), &[branch(name, false)], NOW);
        let current = RowText::build(&commit(&[], "x"), &[branch(name, true)], NOW);
        let head = RowText::build(
            &commit(&[], "x"),
            &[GitRef {
                kind: RefKind::Head,
                name: "HEAD".into(),
                target: id(0xab),
                is_checked_out: false,
            }],
            NOW,
        );
        assert!(!plain.labels[0].is_filled());
        assert!(current.labels[0].is_filled());
        assert!(head.labels[0].is_filled());
        // The same chip width: a bold chip shows fewer characters, but still start and ending.
        let (a, b) = (plain.labels[0].shown(168.), current.labels[0].shown(168.));
        assert_eq!(a.chars().count(), 23);
        assert_eq!(b.chars().count(), 20);
        assert!(b.starts_with("origin/…") && b.ends_with("hide-solo"), "{b}");
    }

    #[test]
    fn two_labels_are_equal_whatever_each_has_cut() {
        let (a, b) = (long_label(), long_label());
        a.shown(100.);
        assert_eq!(a, b);
    }

    #[test]
    fn a_cached_row_is_the_same_allocation_the_second_time() {
        let mut cache = TextCache::default();
        let c = commit(&[], "x");
        let first = cache.get(7, &c, &[], NOW);
        let second = cache.get(7, &c, &[], NOW + 30);
        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn the_date_is_rebuilt_when_the_minute_changes() {
        let mut cache = TextCache::default();
        let mut c = commit(&[], "x");
        c.author_time = NOW - 59 * 60;
        let first = cache.get(7, &c, &[], NOW);
        assert_eq!(&*first.date, "59 minutes ago");
        let later = cache.get(7, &c, &[], NOW + 120);
        assert_eq!(&*later.date, "1 hour ago");
        assert!(!Rc::ptr_eq(&first, &later));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn the_cache_starts_over_when_it_is_full() {
        let mut cache = TextCache::default();
        let c = commit(&[], "x");
        for row in 0..CACHE_ROWS as u32 {
            cache.get(row, &c, &[], NOW);
        }
        assert_eq!(cache.len(), CACHE_ROWS);
        cache.get(CACHE_ROWS as u32, &c, &[], NOW);
        assert_eq!(cache.len(), 1, "it starts over with the row just asked for");
    }

    #[test]
    fn clearing_forgets_every_row() {
        let mut cache = TextCache::default();
        cache.get(1, &commit(&[], "x"), &[], NOW);
        cache.clear();
        assert!(cache.is_empty());
    }
}
