//! The text a search looks for, folded once, and the matching of it against subjects, author
//! names and emails, and object ids. See [`Needle`] for the rules.

use std::mem::size_of;

use crate::oid::{ObjectId, OBJECT_ID_HEX_LEN};

/// The longest query, in characters. A longer text is cut at this many characters.
pub(super) const MAX_QUERY_CHARS: usize = 512;

/// Folds one character for comparing: ASCII letters to lower case, and any other character to its
/// lower-case form when that is exactly one character, which is not ASCII. Anything else stays as
/// it is. So the Kelvin sign (which lower-cases to `k`) and the dotted capital I (which
/// lower-cases to two characters) stay apart from the ASCII letters, and an ASCII query can be
/// searched byte by byte in UTF-8 text with the same result as the folding by characters.
fn fold(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) if !l.is_ascii() => l,
        _ => c,
    }
}

/// A query, folded and prepared for matching.
///
/// # Rules
///
/// - The query is trimmed (Unicode white space at both ends) and cut at [`MAX_QUERY_CHARS`]
///   characters. White space inside is kept and matches itself.
/// - Matching is a substring test, ignoring case. Case is folded character by character with
///   [`fold`], so nothing is allocated per row. Limits: no Unicode normalisation (a precomposed
///   `é` and `e` plus a combining accent are different), no full case folding (`ß` does not match
///   `SS`; a final `ς` does not match `σ`), no locale rules (Turkish dotted and dotless I).
/// - A query of 4 to 40 hex digits is also a hash prefix: it matches ids that start with it.
#[derive(Debug)]
pub(super) struct Needle {
    text: String,
    /// The folded characters, for a query that is not all ASCII.
    chars: Vec<char>,
    /// The lower-case bytes, for a query that is all ASCII; empty otherwise.
    bytes: Vec<u8>,
    /// The hex digits as values 0 to 15, for a query that can be a hash prefix.
    nibbles: Option<Vec<u8>>,
}

impl Needle {
    /// The needle for `query`, or `None` when it is empty after trimming.
    pub(super) fn new(query: &str) -> Option<Needle> {
        let trimmed = query.trim();
        let text = match trimmed.char_indices().nth(MAX_QUERY_CHARS) {
            Some((end, _)) => trimmed.get(..end)?.trim_end(),
            None => trimmed,
        };
        if text.is_empty() {
            return None;
        }
        let ascii = text.is_ascii();
        let nibbles = (ascii && (4..=OBJECT_ID_HEX_LEN).contains(&text.len()))
            .then(|| {
                text.bytes()
                    .map(|b| char::from(b).to_digit(16).map(|d| d as u8))
                    .collect::<Option<Vec<u8>>>()
            })
            .flatten();
        Some(Needle {
            text: text.to_string(),
            chars: if ascii {
                Vec::new()
            } else {
                text.chars().map(fold).collect()
            },
            bytes: if ascii {
                text.bytes().map(|b| b.to_ascii_lowercase()).collect()
            } else {
                Vec::new()
            },
            nibbles,
        })
    }

    /// The trimmed (and, if too long, cut) query text.
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// True when the whole query is ASCII, which makes the byte scan possible.
    pub(super) fn is_ascii(&self) -> bool {
        !self.bytes.is_empty()
    }

    /// The first place at or after `from` where an ASCII needle occurs in `hay`, ignoring ASCII
    /// case. Bytes of other scripts never match, so a hit always starts at a character.
    pub(super) fn find_ascii(&self, hay: &[u8], from: usize) -> Option<usize> {
        let needle = self.bytes.as_slice();
        let (&first, rest) = needle.split_first()?;
        let last_start = hay.len().checked_sub(needle.len())?;
        let upper = first.to_ascii_uppercase();
        let mut at = from;
        while at <= last_start {
            let found = at + first_of(hay.get(at..=last_start)?, first, upper)?;
            let tail = hay.get(found + 1..found + needle.len())?;
            if tail
                .iter()
                .zip(rest)
                .all(|(h, n)| h.to_ascii_lowercase() == *n)
            {
                return Some(found);
            }
            at = found + 1;
        }
        None
    }

    /// True when the needle occurs in `text`, ignoring case.
    pub(super) fn matches(&self, text: &str) -> bool {
        if self.is_ascii() {
            return self.find_ascii(text.as_bytes(), 0).is_some();
        }
        let Some((&first, rest)) = self.chars.split_first() else {
            return false;
        };
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if fold(c) == first {
                let mut tail = chars.clone();
                if rest
                    .iter()
                    .all(|&n| tail.next().is_some_and(|h| fold(h) == n))
                {
                    return true;
                }
            }
        }
        false
    }

    /// True when the query counts as a hash prefix and `id` starts with it.
    pub(super) fn is_hash_prefix_of(&self, id: &ObjectId) -> bool {
        let Some(nibbles) = &self.nibbles else {
            return false;
        };
        let bytes = id.as_bytes();
        nibbles
            .chunks(2)
            .zip(bytes)
            .all(|(pair, &byte)| match pair {
                [high, low] => byte == high << 4 | low,
                [high] => byte >> 4 == *high,
                _ => false,
            })
    }

    /// The length of an ASCII query in bytes (0 for another query).
    pub(super) fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    /// The heap bytes the needle holds.
    pub(super) fn heap_bytes(&self) -> usize {
        self.text.capacity()
            + self.chars.capacity() * size_of::<char>()
            + self.bytes.capacity()
            + self.nibbles.as_ref().map_or(0, Vec::capacity)
    }

    /// True when the query can be a hash prefix: 4 to 40 hex digits.
    pub(super) fn is_hash_query(&self) -> bool {
        self.nibbles.is_some()
    }
}

/// The first place in `window` of `lower` or `upper`. It looks at 16 bytes at a time without
/// stopping, which the compiler turns into vector code, and only then finds the byte.
fn first_of(window: &[u8], lower: u8, upper: u8) -> Option<usize> {
    let mut base = 0;
    for chunk in window.chunks(16) {
        if chunk
            .iter()
            .fold(false, |any, &b| any | (b == lower) | (b == upper))
        {
            let k = chunk.iter().position(|&b| b == lower || b == upper)?;
            return Some(base + k);
        }
        base += chunk.len();
    }
    None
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
