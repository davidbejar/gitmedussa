//! The text a search looks for, folded once, and the matching of it against subjects, author
//! names and emails, and object ids. See [`Needle`] for the rules.

use std::mem::size_of;

use crate::oid::{ObjectId, OBJECT_ID_HEX_LEN};

// Counts the comparisons the matcher makes, in tests, so that they can pin a bound on the work
// of one step without timing anything. Costs nothing in the product.
#[cfg(test)]
thread_local! {
    static WORK: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn tick(n: usize) {
    WORK.with(|w| w.set(w.get() + n as u64));
}

#[cfg(not(test))]
#[inline(always)]
fn tick(_n: usize) {}

/// The comparisons counted on this thread since the last call.
#[cfg(test)]
pub(super) fn take_work() -> u64 {
    WORK.with(|w| w.replace(0))
}

/// The longest query, in characters. A longer text is cut at this many characters.
pub(super) const MAX_QUERY_CHARS: usize = 256;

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
    /// Which of those bytes the scan looks for first: the one least common in text.
    pivot: usize,
    /// The hex digits as values 0 to 15, for a query that can be a hash prefix.
    nibbles: Option<Vec<u8>>,
    /// The failure table of the linear search (Knuth, Morris and Pratt) over `bytes`, or over
    /// `chars` for a query that is not ASCII: where to go on after a mismatch.
    fail: Vec<u32>,
}

/// The failure table of `pattern`: for each place, the length of the longest proper prefix of
/// the pattern up to there that is also its suffix.
fn failure<T: PartialEq>(pattern: &[T]) -> Vec<u32> {
    let mut table = vec![0u32; pattern.len()];
    let mut k = 0usize;
    for i in 1..pattern.len() {
        while k > 0 && pattern[i] != pattern[k] {
            k = table[k - 1] as usize;
        }
        if pattern[i] == pattern[k] {
            k += 1;
        }
        table[i] = k as u32;
    }
    table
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
        let bytes: Vec<u8> = if ascii {
            text.bytes().map(|b| b.to_ascii_lowercase()).collect()
        } else {
            Vec::new()
        };
        let pivot = bytes
            .iter()
            .enumerate()
            .max_by_key(|&(i, &b)| (rarity(b), std::cmp::Reverse(i)))
            .map_or(0, |(i, _)| i);
        let chars: Vec<char> = if ascii {
            Vec::new()
        } else {
            text.chars().map(fold).collect()
        };
        let fail = if ascii {
            failure(&bytes)
        } else {
            failure(&chars)
        };
        Some(Needle {
            fail,
            text: text.to_string(),
            pivot,
            chars,
            bytes,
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
    ///
    /// The time is linear in `hay`, whatever the query. It looks for the needle's rarest byte (in
    /// either case) and compares the whole needle around it, which is fast on ordinary text; when
    /// the comparisons cost more than a few times the distance travelled (a long query of the
    /// text's own repeated byte) it goes on with the linear search.
    pub(super) fn find_ascii(&self, hay: &[u8], from: usize) -> Option<usize> {
        let mut spent = 0usize;
        let mut at = from;
        while let Some(start) = self.candidate(hay, at) {
            let (same, cost) = self.verify(hay, start);
            if same {
                return Some(start);
            }
            spent += cost;
            if spent > Self::allowance(start - from) {
                let rest = hay.get(start + 1..)?;
                return self.search_ascii(rest).map(|k| start + 1 + k);
            }
            at = start + 1;
        }
        None
    }

    /// The comparisons that failed candidates may cost after `distance` bytes of text.
    pub(super) fn allowance(distance: usize) -> usize {
        2 * distance + 64
    }

    /// The first place at or after `from` where the needle's rarest byte (in either case) stands
    /// with room around it for the whole needle: a place the needle might start at, not yet
    /// compared. An ASCII needle only.
    pub(super) fn candidate(&self, hay: &[u8], from: usize) -> Option<usize> {
        let pivot = *self.bytes.get(self.pivot)?;
        let last_start = hay.len().checked_sub(self.bytes.len())?;
        if from > last_start {
            return None;
        }
        // Entry `i` of this window is the pivot byte of a needle that starts at `from + i`.
        let window = hay.get(from + self.pivot..=last_start + self.pivot)?;
        Some(from + first_of(window, pivot, pivot.to_ascii_uppercase())?)
    }

    /// Compares the needle with `hay` at `start`, ignoring ASCII case: whether it is there, and
    /// how many bytes were compared.
    pub(super) fn verify(&self, hay: &[u8], start: usize) -> (bool, usize) {
        let Some(found) = hay.get(start..start + self.bytes.len()) else {
            return (false, 0);
        };
        let mut compared = 0;
        let mut same = true;
        for (h, n) in found.iter().zip(&self.bytes) {
            compared += 1;
            if h.to_ascii_lowercase() != *n {
                same = false;
                break;
            }
        }
        tick(compared);
        (same, compared)
    }

    /// The first place in `hay` where an ASCII needle occurs, ignoring ASCII case, by the linear
    /// search: one look at each byte of `hay` and a bounded number of steps back along the needle.
    pub(super) fn search_ascii(&self, hay: &[u8]) -> Option<usize> {
        let mut matched = 0usize;
        let mut steps = 0;
        let mut found = None;
        for (i, &byte) in hay.iter().enumerate() {
            let byte = byte.to_ascii_lowercase();
            steps += 1;
            while matched > 0 && self.bytes.get(matched) != Some(&byte) {
                steps += 1;
                matched = self.fail.get(matched - 1).map_or(0, |&k| k as usize);
            }
            if self.bytes.get(matched) == Some(&byte) {
                matched += 1;
            }
            if matched == self.bytes.len() {
                found = Some(i + 1 - matched);
                break;
            }
        }
        tick(steps);
        found
    }

    /// True when the needle occurs in `text`, ignoring case. The time is linear in `text`.
    pub(super) fn matches(&self, text: &str) -> bool {
        if self.is_ascii() {
            return self.find_ascii(text.as_bytes(), 0).is_some();
        }
        let mut matched = 0usize;
        let mut steps = 0;
        let mut found = false;
        for c in text.chars() {
            let c = fold(c);
            steps += 1;
            while matched > 0 && self.chars.get(matched) != Some(&c) {
                steps += 1;
                matched = self.fail.get(matched - 1).map_or(0, |&k| k as usize);
            }
            if self.chars.get(matched) == Some(&c) {
                matched += 1;
            }
            if matched == self.chars.len() {
                found = true;
                break;
            }
        }
        tick(steps);
        found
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
            + self.fail.capacity() * size_of::<u32>()
    }

    /// True when the query can be a hash prefix: 4 to 40 hex digits.
    pub(super) fn is_hash_query(&self) -> bool {
        self.nibbles.is_some()
    }
}

/// How rare a lower-case ASCII byte is in the text of commit subjects, from 0 (a space) to 255.
/// A guess from English: letters in the usual order of frequency, then digits, then the rest.
fn rarity(byte: u8) -> u8 {
    const LETTERS: &[u8] = b"etaoinsrhldcumfpgwybvkxjqz";
    match byte {
        b' ' => 0,
        b'a'..=b'z' => 1 + LETTERS.iter().position(|&l| l == byte).unwrap_or(25) as u8,
        b'0'..=b'9' => 30,
        b'.' | b'-' | b'_' | b'/' | b',' | b':' => 35,
        _ => 60,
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
    fn case_pairs_of_different_utf8_lengths_match_both_ways() {
        // Upper and lower case of different byte lengths: the comparison is by characters.
        let pairs = [
            ("\u{23a}", "\u{2c65}"), // Ⱥ (2 bytes) and ⱥ (3 bytes)
            ("\u{1e9e}", "\u{df}"),  // ẞ (3 bytes) and ß (2 bytes)
            ("\u{2126}", "\u{3c9}"), // Ohm sign (3 bytes) and ω (2 bytes)
            ("\u{212b}", "\u{e5}"),  // Angstrom sign (3 bytes) and å (2 bytes)
            ("Σ", "σ"),
            ("Ж", "ж"),
            ("É", "é"),
            ("\u{1c5}", "\u{1c6}"), // the title-case ǅ and ǆ
        ];
        for (upper, lower) in pairs {
            let hay_upper = format!("x{upper}{upper}y");
            let hay_lower = format!("X{lower}{lower}Y");
            let q_upper = format!("{upper}y");
            let q_lower = format!("{lower}y");
            assert!(
                needle(&q_upper).matches(&hay_lower),
                "{upper} in {hay_lower}"
            );
            assert!(
                needle(&q_lower).matches(&hay_upper),
                "{lower} in {hay_upper}"
            );
            assert!(needle(&q_lower).matches(&hay_lower));
        }
        // ẞ lower-cases to ß, but ß does not become SS, nor the reverse.
        assert!(!needle("ss").matches("\u{df}"));
        assert!(!needle("\u{df}").matches("SS"));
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
    fn the_scan_looks_for_the_rarest_byte_and_still_finds_every_place() {
        // "fix" is looked for through its `x`; hits before the `x` could fit are not hits.
        let n = needle("fix");
        assert_eq!(n.find_ascii(b"x fix", 0), Some(2));
        assert_eq!(n.find_ascii(b"ix fix", 0), Some(3));
        assert_eq!(n.find_ascii(b"xxxfi", 0), None);
        assert_eq!(n.find_ascii(b"fiXfiX", 0), Some(0));
        assert_eq!(n.find_ascii(b"fiXfiX", 1), Some(3));
        let z = needle("Razzle zoo");
        assert_eq!(z.find_ascii(b"a Razzle ZOO, razzle zoo", 0), Some(2));
        assert_eq!(z.find_ascii(b"a Razzle ZOO, razzle zoo", 3), Some(14));
        assert_eq!(z.find_ascii(b"zz zoo", 0), None);
        let one = needle("e");
        assert_eq!(one.find_ascii(b"xxE", 0), Some(2));
        assert_eq!(one.find_ascii(b"xxE", 3), None);
    }

    /// The plain way, for the tests: fold both and look for the needle at every place.
    fn plain_contains(hay: &str, query: &str) -> bool {
        let h: Vec<char> = hay.chars().map(fold).collect();
        let n: Vec<char> = query.trim().chars().map(fold).collect();
        h.windows(n.len()).any(|w| w == n.as_slice())
    }

    #[test]
    fn the_linear_searches_agree_with_the_plain_way_on_repetitive_text() {
        // Small alphabets make long partial matches, which is what the failure table is for.
        let alphabets: [&[char]; 3] = [&['a', 'A', 'b'], &['é', 'É', 'è'], &['a', 'é', ' ']];
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        for alphabet in alphabets {
            for _ in 0..3000 {
                let word = |len: usize, next: &mut dyn FnMut(usize) -> usize| {
                    (0..len)
                        .map(|_| alphabet[next(alphabet.len())])
                        .collect::<String>()
                };
                let query = word(1 + next(6), &mut next);
                let hay = word(next(40), &mut next);
                if query.trim().is_empty() {
                    continue;
                }
                let query = query.trim().to_string();
                let n = needle(&query);
                assert_eq!(
                    n.matches(&hay),
                    plain_contains(&hay, &query),
                    "{query:?} in {hay:?}"
                );
                if n.is_ascii() {
                    let first = hay.to_ascii_lowercase().find(&query.to_ascii_lowercase());
                    assert_eq!(
                        n.find_ascii(hay.as_bytes(), 0),
                        first,
                        "{query:?} in {hay:?}"
                    );
                    assert_eq!(
                        n.search_ascii(hay.as_bytes()),
                        first,
                        "{query:?} in {hay:?}"
                    );
                }
            }
        }
    }

    /// Whether `find_ascii` from 0 hands over to the linear search: its own steps, replayed.
    fn hands_over(n: &Needle, hay: &[u8]) -> bool {
        let (mut spent, mut at) = (0, 0);
        while let Some(start) = n.candidate(hay, at) {
            let (same, cost) = n.verify(hay, start);
            if same {
                return false;
            }
            spent += cost;
            if spent > Needle::allowance(start) {
                return true;
            }
            at = start + 1;
        }
        false
    }

    #[test]
    fn the_switch_to_the_linear_search_misses_no_hit_and_finds_the_first() {
        // Mostly the pivot byte with a few others: long repetitive queries fail late at many
        // places, which passes the allowance and hands over to the linear search part-way through.
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut next = move |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        let mut switched = 0;
        for _ in 0..1500 {
            let hay: String = (0..next(900))
                .map(|_| match next(40) {
                    0 => 'a',
                    1 => 'A',
                    2 => 'e',
                    3 => 'B',
                    _ => 'b',
                })
                .collect();
            // `b` is the rarest byte of these queries, so it is the pivot, and it is everywhere.
            let run = 1 + next(80);
            let tail = ["a", "ba", "aB", "", "bA", "ab"][next(6)];
            let query = format!("{}{tail}", "B".repeat(run));
            let n = needle(&query);
            let first = hay.to_ascii_lowercase().find(&query.to_ascii_lowercase());
            let from = next(hay.len() + 1);
            let first_from = hay
                .to_ascii_lowercase()
                .get(from..)
                .and_then(|h| h.find(&query.to_ascii_lowercase()))
                .map(|k| k + from);
            assert_eq!(
                n.find_ascii(hay.as_bytes(), 0),
                first,
                "{query:?} in {hay:?}"
            );
            if hands_over(&n, hay.as_bytes()) {
                switched += 1;
            }
            assert_eq!(
                n.find_ascii(hay.as_bytes(), from),
                first_from,
                "{query:?} from {from}"
            );
            // The whole text as the query.
            if !hay.is_empty() {
                assert_eq!(needle(&hay).find_ascii(hay.as_bytes(), 0), Some(0));
            }
        }
        assert!(
            switched > 100,
            "the linear search was reached {switched} times"
        );
    }

    #[test]
    fn the_heap_bytes_count_the_failure_table() {
        let n = needle(&"ab".repeat(100));
        assert!(
            n.heap_bytes() >= n.text().len() + n.byte_len() + 4 * n.byte_len(),
            "{}",
            n.heap_bytes()
        );
    }

    #[test]
    fn a_long_query_of_the_texts_own_byte_costs_time_in_proportion_to_the_text() {
        let query = format!("{}e", "x".repeat(200));
        let n = needle(&query);
        let hay = "x".repeat(3000);
        take_work();
        assert_eq!(n.find_ascii(hay.as_bytes(), 0), None);
        let ascii = take_work();
        assert!(ascii <= 6 * 3000 + 300, "{ascii}");
        let hay = format!("{}e", "x".repeat(3000));
        assert_eq!(n.find_ascii(hay.as_bytes(), 0), Some(3000 - 200));
        assert!(take_work() <= 6 * 3000 + 300);
        let n = needle(&format!("{}e", "é".repeat(200)));
        assert!(!n.matches(&"é".repeat(3000)));
        assert!(take_work() <= 2 * 3000 + 300);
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
