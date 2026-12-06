//! The order of tags: by version number, highest first.

use std::cmp::Ordering;

/// The display order of two tag names: `Less` means `a` is listed before `b`.
///
/// See the module notes for the rules; names that are not versions come after all versions.
pub fn tag_order(a: &str, b: &str) -> Ordering {
    let _ = (a, b);
    Ordering::Equal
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
