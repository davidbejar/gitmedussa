//! The order of branch, folder and remote names.

use std::cmp::Ordering;

/// Compares two names case-insensitively, then by exact bytes.
///
/// Letters are compared after Unicode simple lower-casing, with no allocation. Names that are
/// equal apart from case are ordered by their bytes (upper case first), so two different names
/// never compare equal and the sort is stable whatever order the refs arrive in.
pub fn cmp_names(a: &str, b: &str) -> Ordering {
    a.chars()
        .flat_map(char::to_lowercase)
        .cmp(b.chars().flat_map(char::to_lowercase))
        .then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_is_ignored_first_and_bytes_break_the_tie() {
        assert_eq!(cmp_names("alpha", "Beta"), Ordering::Less);
        assert_eq!(cmp_names("Beta", "alpha"), Ordering::Greater);
        assert_eq!(cmp_names("Alpha", "alpha"), Ordering::Less);
        assert_eq!(cmp_names("alpha", "Alpha"), Ordering::Greater);
        assert_eq!(cmp_names("same", "same"), Ordering::Equal);
    }

    #[test]
    fn a_prefix_sorts_before_its_extension() {
        assert_eq!(cmp_names("feat", "feature"), Ordering::Less);
        assert_eq!(cmp_names("Feature", "feat"), Ordering::Greater);
    }

    #[test]
    fn digits_are_plain_characters_not_numbers() {
        assert_eq!(cmp_names("item10", "item2"), Ordering::Less);
    }

    #[test]
    fn non_ascii_letters_fold_too() {
        assert_eq!(cmp_names("Ärger", "ärger"), Ordering::Less);
        assert_eq!(cmp_names("ärger", "Zebra"), Ordering::Greater);
        assert_eq!(cmp_names("Éa", "eb"), Ordering::Greater);
    }

    #[test]
    fn the_order_is_total_over_a_shuffled_set() {
        let names = [
            "b", "B", "a", "A", "ab", "aB", "Ab", "AB", "_x", "-y", "é", "E",
        ];
        let mut forward: Vec<&str> = names.to_vec();
        forward.sort_by(|a, b| cmp_names(a, b));
        let mut backward: Vec<&str> = names.iter().rev().copied().collect();
        backward.sort_by(|a, b| cmp_names(a, b));
        assert_eq!(forward, backward);
        for w in forward.windows(2) {
            assert_eq!(cmp_names(w[0], w[1]), Ordering::Less, "{w:?}");
        }
    }
}
