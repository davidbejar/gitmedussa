//! Cutting a long branch or tag name in the middle (DES-0159), as pure logic: how many characters
//! a chip has room for, and the name shortened to that many, keeping its start and its ending.
//!
//! Nothing here shapes text. The room is estimated from the chip's width in the same units as
//! [`super::columns::label_width`] (an average character width plus the chip's chrome), so a name
//! that `label_width` says fits is never cut.

use super::columns::{CHAR_W, CHAR_W_BOLD, CHIP_CHROME};
use std::borrow::Cow;

/// The ellipsis that stands for the cut-out middle.
pub const ELLIPSIS: char = '…';

/// The least ending, in characters, that is left when the start is cut at the first "/": with
/// less, the name is split evenly instead.
const SLASH_ENDING_MIN: usize = 6;

/// How many characters of a name fit in a chip `chip_width` wide, the ellipsis included, in the
/// bold weight when `bold`. At least one, so that a chip that is too narrow for any text still
/// shows the ellipsis.
pub fn chars_fitting(chip_width: f32, bold: bool) -> usize {
    let char_w = if bold { CHAR_W_BOLD } else { CHAR_W };
    // The small addition keeps `label_width`'s own result from rounding down a character.
    let room = ((chip_width - CHIP_CHROME) / char_w + 1e-3).floor();
    if room >= 1. {
        room as usize
    } else {
        1
    }
}

/// `name` as it reads in at most `budget` characters (the ellipsis counted; a budget under one is
/// taken as one). A name that fits is returned as it is, borrowed. A longer one keeps its start
/// and its ending around one ellipsis; the ending gets the extra character of an odd split. When
/// the name has a "/" and the room allows, the start is everything up to and including the first
/// "/", so that `origin/` stays readable.
pub fn cut_in_the_middle(name: &str, budget: usize) -> Cow<'_, str> {
    let budget = budget.max(1);
    let total = name.chars().count();
    if total <= budget {
        return Cow::Borrowed(name);
    }
    // One place is the ellipsis; the rest is shared between the start and the ending.
    let keep = budget - 1;
    let mut head = keep / 2;
    // The start up to the first "/" (that is, "origin/"), if it leaves a readable ending.
    if let Some(slash) = name.chars().position(|c| c == '/') {
        if slash < keep && keep - (slash + 1) >= SLASH_ENDING_MIN {
            head = slash + 1;
        }
    }
    let tail = keep - head;
    let head_end = name.char_indices().nth(head).map_or(name.len(), |(i, _)| i);
    let tail_start = name
        .char_indices()
        .nth(total - tail)
        .map_or(name.len(), |(i, _)| i);
    let mut cut = String::with_capacity(head_end + ELLIPSIS.len_utf8() + name.len() - tail_start);
    cut.push_str(&name[..head_end]);
    cut.push(ELLIPSIS);
    cut.push_str(&name[tail_start..]);
    Cow::Owned(cut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::columns::{label_width, label_width_in};

    fn owned(name: &str, budget: usize) -> String {
        cut_in_the_middle(name, budget).into_owned()
    }

    #[test]
    fn a_name_that_fits_is_returned_as_it_is_without_a_copy() {
        let name = "feature/x";
        let cut = cut_in_the_middle(name, 9);
        assert!(matches!(cut, Cow::Borrowed(s) if std::ptr::eq(s, name)));
        assert!(matches!(cut_in_the_middle(name, 50), Cow::Borrowed(_)));
        assert!(matches!(cut_in_the_middle("", 3), Cow::Borrowed("")));
    }

    #[test]
    fn a_name_one_character_too_long_is_cut() {
        assert_eq!(owned("abcdefghij", 9), "abcd…ghij");
        assert_eq!(owned("abcdefghij", 10), "abcdefghij");
    }

    #[test]
    fn the_start_up_to_the_first_slash_stays_when_the_room_allows() {
        assert_eq!(
            owned("origin/feature/selection-hide-solo", 17),
            "origin/…hide-solo"
        );
        assert_eq!(
            owned("origin/feature/selection-hide-solo", 24),
            "origin/…ection-hide-solo"
        );
    }

    #[test]
    fn a_slash_start_that_would_leave_too_little_ending_gives_way_to_an_even_split() {
        // "origin/" would leave 10 - 1 - 7 = 2 characters of ending.
        assert_eq!(owned("origin/feature-extra", 10), "orig…extra");
    }

    #[test]
    fn a_name_without_a_slash_is_split_evenly_with_the_extra_character_at_the_end() {
        assert_eq!(owned("abcdefghijkl", 6), "ab…jkl");
        assert_eq!(owned("abcdefghijkl", 5), "ab…kl");
    }

    #[test]
    fn a_very_small_budget_still_gives_an_ellipsis_and_never_goes_over() {
        assert_eq!(owned("abcdef", 1), "…");
        assert_eq!(owned("abcdef", 0), "…");
        assert_eq!(owned("abcdef", 2), "…f");
        assert_eq!(owned("abcdef", 3), "a…f");
    }

    #[test]
    fn it_never_goes_over_the_budget_and_keeps_the_ending() {
        let names = [
            "origin/feature/selection-hide-solo",
            "release/1.0.0-rc.1+build.5",
            "a/b/c/d/e/f/g/h/i/j/k/l",
            "no-slash-at-all-in-this-long-name",
            "trailing/slash/",
            "/leading-slash-name-that-is-long",
            "ünïcödé/fëature/sélection-hidé-solo",
            "日本語のブランチ名/機能/選択を隠す",
        ];
        for name in names {
            let total = name.chars().count();
            for budget in 0..=total + 2 {
                let cut = owned(name, budget);
                let used = cut.chars().count();
                assert!(
                    used <= budget.max(1),
                    "{name} at {budget}: {cut} is {used} characters"
                );
                if total > budget.max(1) {
                    assert!(cut.contains(ELLIPSIS), "{name} at {budget}: {cut}");
                    if budget >= 2 {
                        let last = name.chars().last().unwrap();
                        assert_eq!(cut.chars().last(), Some(last), "{name} at {budget}: {cut}");
                    }
                } else {
                    assert_eq!(cut, name, "{name} at {budget}");
                }
            }
        }
    }

    #[test]
    fn it_cuts_between_characters_never_inside_one() {
        assert_eq!(owned("ééééééééé", 5), "éé…éé");
        assert_eq!(owned("日本語日本語日本語", 4), "日…本語");
    }

    #[test]
    fn the_room_grows_with_the_chip_and_is_at_least_one_character() {
        assert_eq!(chars_fitting(0., false), 1);
        assert_eq!(chars_fitting(20., false), 1);
        assert_eq!(chars_fitting(20., true), 1);
        assert!(chars_fitting(100., false) < chars_fitting(168., false));
        assert!(chars_fitting(168., false) >= 20);
    }

    #[test]
    fn a_bold_chip_has_room_for_fewer_characters_than_a_regular_one() {
        // Bold letters are wider: measured on the Mac's system font, a name that fills a regular
        // chip overflows a bold one by up to 8 % (see DES-0159).
        for width in [60., 84., 100., 120., 168.] {
            assert!(
                chars_fitting(width, true) < chars_fitting(width, false),
                "{width}"
            );
        }
        assert_eq!(chars_fitting(168., false), 23);
        assert_eq!(chars_fitting(168., true), 20);
    }

    #[test]
    fn a_name_the_chip_width_estimate_fits_is_never_cut() {
        for name in ["main", "feature/offline-sync", "origin/feature/sel", "ééé"] {
            for bold in [false, true] {
                let width = label_width_in(name, bold);
                assert!(
                    chars_fitting(width, bold) >= name.chars().count(),
                    "{name} (bold {bold}): {} characters fit in {width}",
                    chars_fitting(width, bold)
                );
            }
            assert_eq!(label_width(name), label_width_in(name, false));
        }
    }
}
