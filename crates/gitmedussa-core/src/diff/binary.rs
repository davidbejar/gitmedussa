//! Binary detection, with Git's rule.

/// How many bytes from the start of a file Git looks at (`FIRST_FEW_BYTES`).
pub const BINARY_SNIFF_LEN: usize = 8000;

/// Whether a file is binary, given its first bytes: a NUL byte among the first
/// [`BINARY_SNIFF_LEN`] (8,000) bytes means binary, exactly as in Git. A longer prefix is allowed;
/// bytes past the 8,000th are ignored, so the caller need not read more than 8,000 bytes of a
/// file. An empty file is not binary.
pub fn is_binary(prefix: &[u8]) -> bool {
    prefix[..prefix.len().min(BINARY_SNIFF_LEN)].contains(&0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_empty_are_not_binary() {
        assert!(!is_binary(b""));
        assert!(!is_binary(b"hello\nworld\n"));
        assert!(!is_binary("caf\u{e9}".as_bytes()));
        assert!(!is_binary(b"\xff\xfe not utf-8 but no nul"));
    }

    #[test]
    fn a_nul_byte_means_binary() {
        assert!(is_binary(b"\0"));
        assert!(is_binary(b"abc\0def"));
    }

    #[test]
    fn only_the_first_8000_bytes_count() {
        let mut data = vec![b'a'; BINARY_SNIFF_LEN];
        data.push(0);
        assert!(!is_binary(&data), "a NUL at offset 8000 is past the window");
        data[BINARY_SNIFF_LEN - 1] = 0;
        assert!(is_binary(&data), "a NUL at offset 7999 is inside it");
    }

    #[test]
    fn matches_git_on_the_boundary() {
        // Git: "binary" iff memchr(buf, 0, min(len, 8000)). Same window as above.
        assert_eq!(BINARY_SNIFF_LEN, 8000);
    }
}
