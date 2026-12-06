//! The order of tags: by version number, highest first.
//!
//! A tag name is a *version* when it is an optional `v` or `V` and then a digit. The version is
//! read in three parts, with no dependency:
//!
//! - **The number.** Runs of digits separated by `.`, or by `-` when a digit follows the dash.
//!   So `v1.4.0`, `1.4`, `2024.05.01` and the date `2024-05-01` are all numbers, and `v1.0-2`
//!   is `1.0.2`. Digit runs are compared by length and then by bytes after dropping leading
//!   zeros, so no number overflows (`v99999999999999999999` is fine). Missing parts count as
//!   zero: `1.4` and `1.4.0` have the same precedence.
//! - **The pre-release.** What follows the number, up to a `+`: `-rc.1`, `-beta2`, `rc1`. It is
//!   cut into parts at `.`, `-` and `_` and between letters and digits, so `rc10` is above `rc2`.
//!   Number parts compare as numbers and are lower than word parts; words compare ignoring case;
//!   when one list is the start of the other, the shorter one is lower. A release (no
//!   pre-release) is above all its pre-releases.
//! - **Build metadata** (from a `+`) is ignored.
//!
//! Versions come first, highest first. Names that are not versions (`latest`, `release-1.0`)
//! come after them, by [`cmp_names`](super::cmp_names). Two names with the same precedence
//! (`v1.4` and `1.4.0`) are ordered by name, so the order is total.

use std::cmp::Ordering;

use super::collate::cmp_names;

/// One part of a pre-release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part<'a> {
    /// Digits, leading zeros dropped.
    Number(&'a str),
    /// A run of other characters.
    Word(&'a str),
}

/// A tag name read as a version.
struct Version<'a> {
    /// The digit runs of the number, leading zeros dropped.
    number: Vec<&'a str>,
    pre: Vec<Part<'a>>,
}

/// Compares two digit runs that have no leading zeros.
fn cmp_digits(a: &str, b: &str) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

fn strip_zeros(digits: &str) -> &str {
    digits.trim_start_matches('0')
}

impl<'a> Version<'a> {
    fn parse(name: &'a str) -> Option<Version<'a>> {
        let bytes = name.as_bytes();
        let mut at = usize::from(matches!(bytes.first(), Some(b'v' | b'V')));
        if !bytes.get(at).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        let mut number = Vec::new();
        loop {
            let start = at;
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            number.push(strip_zeros(&name[start..at]));
            let more = matches!(bytes.get(at), Some(b'.' | b'-'))
                && bytes.get(at + 1).is_some_and(u8::is_ascii_digit);
            if !more {
                break;
            }
            at += 1;
        }
        let rest = &name[at..];
        let rest = rest.split('+').next().unwrap_or_default();
        Some(Version {
            number,
            pre: pre_release_parts(rest),
        })
    }

    /// The precedence: `Greater` is the higher version.
    fn precedence(&self, other: &Version<'_>) -> Ordering {
        let len = self.number.len().max(other.number.len());
        for i in 0..len {
            let a = self.number.get(i).copied().unwrap_or("");
            let b = other.number.get(i).copied().unwrap_or("");
            match cmp_digits(a, b) {
                Ordering::Equal => {}
                different => return different,
            }
        }
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => cmp_parts(&self.pre, &other.pre),
        }
    }
}

/// Cuts a pre-release into number and word parts.
fn pre_release_parts(text: &str) -> Vec<Part<'_>> {
    let is_separator = |c: char| matches!(c, '.' | '-' | '_');
    let mut parts = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some(&(start, first)) = chars.peek() {
        if is_separator(first) {
            chars.next();
            continue;
        }
        let digits = first.is_ascii_digit();
        let mut end = text.len();
        while let Some(&(at, c)) = chars.peek() {
            if is_separator(c) || c.is_ascii_digit() != digits {
                end = at;
                break;
            }
            chars.next();
        }
        let piece = &text[start..end];
        parts.push(if digits {
            Part::Number(strip_zeros(piece))
        } else {
            Part::Word(piece)
        });
    }
    parts
}

fn cmp_parts(a: &[Part<'_>], b: &[Part<'_>]) -> Ordering {
    for (x, y) in a.iter().zip(b) {
        let order = match (x, y) {
            (Part::Number(x), Part::Number(y)) => cmp_digits(x, y),
            (Part::Number(_), Part::Word(_)) => Ordering::Less,
            (Part::Word(_), Part::Number(_)) => Ordering::Greater,
            (Part::Word(x), Part::Word(y)) => x
                .chars()
                .flat_map(char::to_lowercase)
                .cmp(y.chars().flat_map(char::to_lowercase)),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// The display order of two tag names: `Less` means `a` is listed before `b`.
///
/// See the module notes for the rules. It parses both names on every call; a caller that sorts
/// many tags should use [`sort_tags_by_name`], which parses each name once.
pub fn tag_order(a: &str, b: &str) -> Ordering {
    order_parsed(a, Version::parse(a).as_ref(), b, Version::parse(b).as_ref())
}

fn order_parsed(a: &str, va: Option<&Version<'_>>, b: &str, vb: Option<&Version<'_>>) -> Ordering {
    match (va, vb) {
        (Some(x), Some(y)) => y.precedence(x).then_with(|| cmp_names(a, b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => cmp_names(a, b),
    }
}

/// Sorts `items` in the tag display order of the name `name_of` gives for each, parsing every
/// name once.
pub(crate) fn sort_tags_by_name<T>(items: &mut Vec<T>, name_of: impl Fn(&T) -> &str) {
    let mut keyed: Vec<(Option<Version<'_>>, usize)> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (Version::parse(name_of(item)), i))
        .collect();
    keyed.sort_by(|(va, a), (vb, b)| {
        order_parsed(
            name_of(&items[*a]),
            va.as_ref(),
            name_of(&items[*b]),
            vb.as_ref(),
        )
    });
    let order: Vec<usize> = keyed.into_iter().map(|(_, i)| i).collect();
    let mut slots: Vec<Option<T>> = items.drain(..).map(Some).collect();
    items.extend(order.into_iter().filter_map(|i| slots[i].take()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(names: &[&str]) -> Vec<String> {
        let mut v: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        v.sort_by(|a, b| tag_order(a, b));
        v
    }

    #[test]
    fn a_release_ranks_above_its_pre_releases_and_higher_above_lower() {
        assert_eq!(
            sorted(&["v1.3.0", "v1.4.0-rc.1", "v1.4.0"]),
            ["v1.4.0", "v1.4.0-rc.1", "v1.3.0"]
        );
    }

    #[test]
    fn numbers_compare_as_numbers() {
        assert_eq!(sorted(&["v9", "v10", "v2"]), ["v10", "v9", "v2"]);
        assert_eq!(sorted(&["v1.9.0", "v1.10.0"]), ["v1.10.0", "v1.9.0"]);
        assert_eq!(sorted(&["1.2.3", "1.2.10"]), ["1.2.10", "1.2.3"]);
    }

    #[test]
    fn a_leading_v_is_optional_and_does_not_decide_the_order() {
        assert_eq!(sorted(&["v1.0", "2.0", "V3.0"]), ["V3.0", "2.0", "v1.0"]);
    }

    #[test]
    fn missing_trailing_zeros_are_the_same_version() {
        // Equal precedence: the name decides, and the same way every time.
        let a = sorted(&["v1.4", "v1.4.0", "1.4.0", "v1.4.1"]);
        let b = sorted(&["1.4.0", "v1.4.1", "v1.4.0", "v1.4"]);
        assert_eq!(a, b);
        assert_eq!(a[0], "v1.4.1");
        assert_eq!(a.len(), 4);
    }

    #[test]
    fn leading_zeros_and_huge_numbers_do_not_overflow() {
        assert_eq!(sorted(&["v1.02", "v1.1"]), ["v1.02", "v1.1"]);
        assert_eq!(
            sorted(&[
                "v99999999999999999999999999",
                "v100000000000000000000000000"
            ]),
            [
                "v100000000000000000000000000",
                "v99999999999999999999999999"
            ]
        );
    }

    #[test]
    fn pre_releases_compare_by_their_parts() {
        assert_eq!(
            sorted(&[
                "v2.0.0-alpha",
                "v2.0.0-beta.2",
                "v2.0.0-beta.11",
                "v2.0.0-rc.1"
            ]),
            [
                "v2.0.0-rc.1",
                "v2.0.0-beta.11",
                "v2.0.0-beta.2",
                "v2.0.0-alpha"
            ]
        );
        // A number part is lower than a word part, as in semantic versioning.
        assert_eq!(
            sorted(&["v1.0.0-rc.1", "v1.0.0-rc.x"]),
            ["v1.0.0-rc.x", "v1.0.0-rc.1"]
        );
    }

    #[test]
    fn rc10_is_above_rc2() {
        assert_eq!(
            sorted(&["v1.0-rc2", "v1.0-rc10"]),
            ["v1.0-rc10", "v1.0-rc2"]
        );
    }

    #[test]
    fn build_metadata_is_ignored_for_precedence() {
        let v = sorted(&["v1.0.0+b", "v1.0.0+a", "v1.0.1"]);
        assert_eq!(v[0], "v1.0.1");
        assert_eq!(&v[1..], ["v1.0.0+a", "v1.0.0+b"]);
    }

    #[test]
    fn a_dash_and_a_digit_continue_the_number_so_dates_sort_as_dates() {
        assert_eq!(
            sorted(&["2024-05-01", "2024-12-31", "2025-01-01", "2024-05-02"]),
            ["2025-01-01", "2024-12-31", "2024-05-02", "2024-05-01"]
        );
        assert_eq!(
            sorted(&["2024.05.01", "2024.12.31"]),
            ["2024.12.31", "2024.05.01"]
        );
        assert_eq!(sorted(&["20240501", "20241231"]), ["20241231", "20240501"]);
        // The same rule: `v1.0-2` is the number 1.0.2, above `v1.0`, and below `v1.1`.
        assert_eq!(
            sorted(&["v1.0", "v1.1", "v1.0-2"]),
            ["v1.1", "v1.0-2", "v1.0"]
        );
    }

    #[test]
    fn names_that_are_not_versions_come_after_by_name() {
        assert_eq!(
            sorted(&["zeta", "v1.0", "Alpha", "release-1.0", "nightly", "v2.0"]),
            ["v2.0", "v1.0", "Alpha", "nightly", "release-1.0", "zeta"]
        );
        // A bare `v`, an empty name, and a word that starts with v are not versions.
        assert_eq!(sorted(&["v", "version", "v1"]), ["v1", "v", "version"]);
        assert_eq!(sorted(&["", "v1"]), ["v1", ""]);
    }

    #[test]
    fn the_order_is_total_over_a_shuffled_set() {
        let names = [
            "v1.4.0",
            "v1.4",
            "1.4.0",
            "v1.4.0-rc.1",
            "v1.4.0-rc1",
            "v1.3.0",
            "v10",
            "v9",
            "2024-05-01",
            "2024.05.01",
            "latest",
            "Latest",
            "stable",
            "v1.0.0+x",
            "v1.0.0",
            "V1.0.0",
            "",
        ];
        let reference = sorted(&names);
        let mut reversed: Vec<&str> = names.iter().rev().copied().collect();
        for _ in 0..3 {
            reversed.rotate_left(5);
            assert_eq!(sorted(&reversed), reference);
        }
        for w in reference.windows(2) {
            assert_eq!(tag_order(&w[0], &w[1]), Ordering::Less, "{w:?}");
            assert_eq!(tag_order(&w[1], &w[0]), Ordering::Greater, "{w:?}");
        }
    }
}
