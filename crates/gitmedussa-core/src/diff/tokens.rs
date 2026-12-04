//! How lines become tokens for `gix-imara-diff`: slices of the input, compared whole or with all
//! whitespace ignored. Private to the diff module.

use std::hash::{Hash, Hasher};

use gix_imara_diff::TokenSource;

/// Git's whitespace for `-w`: space, `\t`, `\n` and `\r` only. Vertical tab and form feed are
/// *not* whitespace to `git diff -w` (checked against Git 2.54 in the tests).
#[inline]
pub(super) fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// One line, terminator included. With `IGNORE_WS` two lines are equal when their non-whitespace
/// bytes are; otherwise when all their bytes are, so a CRLF line differs from the same line
/// ending in LF, and a last line without a terminator differs from the same line with one.
#[derive(Clone, Copy)]
pub(super) struct LineKey<'a, const IGNORE_WS: bool>(pub(super) &'a [u8]);

impl<const IGNORE_WS: bool> LineKey<'_, IGNORE_WS> {
    /// The key of `bytes`, to compare it with another.
    pub(super) fn key(bytes: &[u8]) -> LineKey<'_, IGNORE_WS> {
        LineKey(bytes)
    }
}

impl<const IGNORE_WS: bool> AsRef<[u8]> for LineKey<'_, IGNORE_WS> {
    fn as_ref(&self) -> &[u8] {
        self.0
    }
}

impl<const IGNORE_WS: bool> PartialEq for LineKey<'_, IGNORE_WS> {
    fn eq(&self, other: &Self) -> bool {
        if self.0 == other.0 {
            return true;
        }
        IGNORE_WS
            && self
                .0
                .iter()
                .filter(|&&b| !is_space(b))
                .eq(other.0.iter().filter(|&&b| !is_space(b)))
    }
}

impl<const IGNORE_WS: bool> Eq for LineKey<'_, IGNORE_WS> {}

impl<const IGNORE_WS: bool> Hash for LineKey<'_, IGNORE_WS> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if IGNORE_WS {
            // One value computed over the non-whitespace bytes, not one `write` per run: a
            // hasher's result may depend on how the same bytes are cut into writes.
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for &b in self.0.iter().filter(|&&b| !is_space(b)) {
                h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
            }
            state.write_u64(h);
        } else {
            self.0.hash(state);
        }
    }
}

/// The lines of one buffer, read off its [`super::LineIndex`] (no second scan for newlines).
#[derive(Clone, Copy)]
pub(super) struct Tokens<'a, const IGNORE_WS: bool> {
    data: &'a [u8],
    starts: &'a [u32],
}

impl<'a, const IGNORE_WS: bool> Tokens<'a, IGNORE_WS> {
    pub(super) fn new(data: &'a [u8], starts: &'a [u32]) -> Self {
        Tokens { data, starts }
    }
}

impl<'a, const IGNORE_WS: bool> Iterator for Tokens<'a, IGNORE_WS> {
    type Item = LineKey<'a, IGNORE_WS>;

    fn next(&mut self) -> Option<Self::Item> {
        let (&start, rest) = self.starts.split_first()?;
        let &end = rest.first()?;
        self.starts = rest;
        Some(LineKey(&self.data[start as usize..end as usize]))
    }
}

impl<'a, const IGNORE_WS: bool> TokenSource for Tokens<'a, IGNORE_WS> {
    type Token = LineKey<'a, IGNORE_WS>;
    type Tokenizer = Self;

    fn tokenize(&self) -> Self::Tokenizer {
        *self
    }

    fn estimate_tokens(&self) -> u32 {
        self.starts.len().saturating_sub(1) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::BuildHasher;

    fn key<const W: bool>(bytes: &[u8]) -> LineKey<'_, W> {
        LineKey(bytes)
    }

    #[test]
    fn whole_line_comparison_sees_terminators() {
        assert!(key::<false>(b"a\n") == key::<false>(b"a\n"));
        assert!(key::<false>(b"a\n") != key::<false>(b"a\r\n"));
        assert!(key::<false>(b"a\n") != key::<false>(b"a"));
        assert!(key::<false>(b"a b") != key::<false>(b"ab"));
    }

    #[test]
    fn ignoring_whitespace_compares_the_other_bytes() {
        assert!(key::<true>(b"a b\n") == key::<true>(b" ab"));
        assert!(key::<true>(b"\t\r\n") == key::<true>(b""));
        // Git's -w does not treat \v and \f as whitespace: each is checked on its own, so adding
        // either byte to `is_space` turns one of these two lines red.
        assert!(key::<true>(b"a\x0bb") != key::<true>(b"ab"));
        assert!(key::<true>(b"ab\x0c") != key::<true>(b"ab"));
        assert!(key::<true>(b"ab") != key::<true>(b"ac"));
        assert!(key::<true>(b"ab") != key::<true>(b"abc"));
    }

    #[test]
    fn equal_keys_hash_equal_whatever_the_whitespace() {
        // One `RandomState` for all calls: a new one per call would hash differently.
        let state = std::collections::hash_map::RandomState::new();
        let h = |bytes: &'static [u8]| state.hash_one(key::<true>(bytes));
        assert_eq!(h(b"a b c\n"), h(b"abc"));
        assert_eq!(h(b"  abc  "), h(b"a\tb\tc\r\n"));
        assert_eq!(h(b"\n"), h(b""));
        assert_ne!(h(b"abc"), h(b"abd"));
    }

    #[test]
    fn tokens_walk_the_line_starts() {
        let data = b"ab\ncd\ne";
        let starts = [0u32, 3, 6, 7];
        let got: Vec<&[u8]> = Tokens::<false>::new(data, &starts).map(|k| k.0).collect();
        assert_eq!(got, [&b"ab\n"[..], b"cd\n", b"e"]);
        assert_eq!(Tokens::<false>::new(data, &starts).estimate_tokens(), 3);
        assert_eq!(Tokens::<false>::new(b"", &[0]).count(), 0);
    }
}
