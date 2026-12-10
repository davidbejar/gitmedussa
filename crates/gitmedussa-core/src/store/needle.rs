//! The text a search looks for, folded once, and the matching of it against subjects, author
//! names and emails, and object ids. See [`Needle`] for the rules.

use crate::oid::ObjectId;

/// The longest query, in characters. A longer text is cut at this many characters.
pub(super) const MAX_QUERY_CHARS: usize = 512;

/// A query, folded and prepared for matching.
#[derive(Debug)]
pub(super) struct Needle {
    text: String,
}

impl Needle {
    /// The needle for `query`, or `None` when it is empty after trimming.
    pub(super) fn new(query: &str) -> Option<Needle> {
        let _ = query;
        None
    }

    /// The trimmed (and, if too long, cut) query text.
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// True when the whole query is ASCII, which makes the byte scan possible.
    pub(super) fn is_ascii(&self) -> bool {
        false
    }

    /// The first place at or after `from` where an ASCII needle occurs in `hay`.
    pub(super) fn find_ascii(&self, hay: &[u8], from: usize) -> Option<usize> {
        let _ = (hay, from);
        None
    }

    /// True when the needle occurs in `text`, ignoring case.
    pub(super) fn matches(&self, text: &str) -> bool {
        let _ = text;
        false
    }

    /// True when the query counts as a hash prefix and `id` starts with it.
    pub(super) fn is_hash_prefix_of(&self, id: &ObjectId) -> bool {
        let _ = id;
        false
    }

    /// True when the query can be a hash prefix: 4 to 40 hex digits.
    pub(super) fn is_hash_query(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needle(q: &str) -> Needle {
        Needle::new(q).expect("a needle")
    }

    fn id(hex: &str) -> ObjectId {
        ObjectId::from_hex(&format!("{hex:0<40}")).unwrap()
    }

    #[test]
    fn an_empty_or_blank_query_has_no_needle() {
        assert!(Needle::new("").is_none());
        assert!(Needle::new("  \t ").is_none());
    }

    #[test]
    fn the_query_is_trimmed_and_cut() {
        assert_eq!(needle("  Fix bug \n").text(), "Fix bug");
        let long = "é".repeat(MAX_QUERY_CHARS + 50);
        assert_eq!(needle(&long).text().chars().count(), MAX_QUERY_CHARS);
    }

    #[test]
    fn ascii_matching_ignores_case() {
        let n = needle("fix PARSER");
        assert!(n.is_ascii());
        assert!(n.matches("Fix parser crash"));
        assert!(n.matches("x FIX Parser"));
        assert!(!n.matches("fix  parser"));
        assert!(!n.matches("fix"));
        assert!(!n.matches(""));
    }

    #[test]
    fn an_ascii_needle_does_not_match_inside_other_scripts() {
        // The Kelvin sign and the dotted capital I lower-case to ASCII letters; they stay apart.
        assert!(!needle("k").matches("\u{212a}"));
        assert!(!needle("i").matches("\u{130}"));
        assert!(needle("k").matches("a\u{e9}K"));
    }

    #[test]
    fn non_ascii_matching_folds_each_character() {
        assert!(needle("zoë").matches("Author ZOË Smith"));
        assert!(needle("ZOË").matches("zoë"));
        assert!(needle("привет").matches("ПРИВЕТ, мир"));
        assert!(needle("ΟΔΥΣΣΕΑΣ").matches("Οδυσσέας ΟΔΥΣΣΕΑΣ"));
        assert!(needle("名前").matches("x 名前 y"));
        assert!(!needle("zoë").matches("zoe"));
        assert!(!needle("é").matches("e"));
        assert!(needle("\u{130}stanbul").matches("\u{130}STANBUL"));
    }

    #[test]
    fn the_scan_finds_the_first_hit_from_a_start() {
        let n = needle("Fix");
        assert!(n.is_ascii());
        let hay = b"a FIX b fix c";
        assert_eq!(n.find_ascii(hay, 0), Some(2));
        assert_eq!(n.find_ascii(hay, 3), Some(8));
        assert_eq!(n.find_ascii(hay, 9), None);
        assert_eq!(n.find_ascii(b"fi", 0), None);
        assert_eq!(n.find_ascii(b"xxfi", 0), None);
        assert_eq!(n.find_ascii(b"xxfix", 0), Some(2));
        assert_eq!(n.find_ascii(b"fix", 7), None);
        assert_eq!(n.find_ascii("é fix".as_bytes(), 0), Some(3));
    }

    #[test]
    fn a_hash_query_is_four_to_forty_hex_digits() {
        assert!(!needle("abc").is_hash_query());
        assert!(needle("abcd").is_hash_query());
        assert!(needle("ABCD1234").is_hash_query());
        assert!(!needle("abcg").is_hash_query());
        assert!(!needle("ab cd").is_hash_query());
        assert!(needle(&"a".repeat(40)).is_hash_query());
        assert!(!needle(&"a".repeat(41)).is_hash_query());
    }

    #[test]
    fn a_hash_prefix_is_compared_by_nibbles() {
        let target = id("deadbeef12");
        for q in ["dead", "DEADB", "deadbeef", "deadbeef12", "deadbee"] {
            assert!(needle(q).is_hash_prefix_of(&target), "{q}");
        }
        for q in ["deae", "eadb", "deadbeef13", "deadc", "0ead"] {
            assert!(!needle(q).is_hash_prefix_of(&target), "{q}");
        }
        // Not a hash query: never a prefix.
        assert!(!needle("dea").is_hash_prefix_of(&target));
        assert!(needle(&format!("{:0<40}", "deadbeef12")).is_hash_prefix_of(&target));
    }
}
