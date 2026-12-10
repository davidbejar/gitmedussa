//! The escaping of one value in the settings file: a path or a name, written as text and read back
//! to exactly what it was.
//!
//! Plain text stays plain: letters, digits, punctuation and every non-ASCII character that is
//! valid Unicode are written as they are, so a file with a path like `~/code/café` is readable.
//! What would break the line format or cannot be text is written as an escape:
//!
//! - `%XX` (two hex digits, upper case when written) is the byte or UTF-16 unit `XX`. It is used
//!   for `%` itself, the control characters (including the line breaks and the tab), DEL, and, on
//!   macOS, every byte that is not valid UTF-8 (a macOS file name may hold any byte but `/` and
//!   NUL).
//! - `%uXXXX` (four hex digits) is one UTF-16 unit. It is used for the characters U+0080 to U+009F
//!   and U+2028 and U+2029 (some editors treat them as line breaks), and, on Windows, for an
//!   unpaired surrogate (a Windows file name is a run of 16-bit units that need not be valid
//!   UTF-16).
//! - In a value that runs to the end of the line, a space at the start or at the end is written
//!   `%20`, so that an editor or a tool that trims lines cannot change the path. In a token
//!   (a value followed by more text on the line) every space is written `%20`.
//!
//! A file written on one system and read on the other reads back as well as the other system can
//! represent it; the file lives in a per-user folder and is not meant to travel.

use std::ffi::{OsStr, OsString};

/// Where a value sits on its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// It runs to the end of the line: only a space at either end is escaped.
    EndOfLine,
    /// More text follows on the line, split at spaces: every space is escaped.
    Token,
}

/// Appends `text` to `out`, escaped.
pub(super) fn escape_str(text: &str, place: Place, out: &mut String) {
    let _ = (text, place, out);
    todo!()
}

/// Appends `path`, escaped; see the module documentation for what is written for text that is
/// not valid Unicode.
pub(super) fn escape_os(path: &OsStr, place: Place, out: &mut String) {
    let _ = (path, place, out);
    todo!()
}

/// The text `text` stands for, or `None` for a damaged escape or text that is not valid
/// Unicode.
pub(super) fn unescape_str(text: &str) -> Option<String> {
    let _ = text;
    todo!()
}

/// The path `text` stands for, or `None` for a damaged escape or an embedded NUL.
pub(super) fn unescape_os(text: &str) -> Option<OsString> {
    let _ = text;
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn esc(text: &str, place: Place) -> String {
        let mut out = String::new();
        escape_str(text, place, &mut out);
        out
    }

    fn round_trip_os(path: &OsStr, place: Place) -> OsString {
        let mut out = String::new();
        escape_os(path, place, &mut out);
        assert!(
            !out.contains('\n') && !out.contains('\r'),
            "one line: {out:?}"
        );
        unescape_os(&out).unwrap_or_else(|| panic!("reads back: {out:?}"))
    }

    #[test]
    fn plain_text_is_written_as_it_is() {
        assert_eq!(esc("~/code/example", Place::EndOfLine), "~/code/example");
        assert_eq!(
            esc("~/code/caf\u{e9}/\u{65e5}\u{672c}", Place::EndOfLine),
            "~/code/caf\u{e9}/\u{65e5}\u{672c}"
        );
        assert_eq!(esc("a=b #c [d]", Place::EndOfLine), "a=b #c [d]");
    }

    #[test]
    fn percent_controls_and_line_separators_are_escaped() {
        assert_eq!(esc("100%", Place::EndOfLine), "100%25");
        assert_eq!(esc("a\nb\rc\td", Place::EndOfLine), "a%0Ab%0Dc%09d");
        assert_eq!(esc("a\u{7f}\0b", Place::EndOfLine), "a%7F%00b");
        assert_eq!(
            esc("a\u{85}b\u{2028}c\u{2029}", Place::EndOfLine),
            "a%u0085b%u2028c%u2029"
        );
    }

    #[test]
    fn spaces_at_the_ends_of_a_value_are_escaped_but_not_inside() {
        assert_eq!(esc(" a b ", Place::EndOfLine), "%20a b%20");
        assert_eq!(esc(" ", Place::EndOfLine), "%20");
        assert_eq!(esc("  ", Place::EndOfLine), "%20%20");
        assert_eq!(esc("a b", Place::Token), "a%20b");
    }

    #[test]
    fn strings_round_trip_through_both_places() {
        for place in [Place::EndOfLine, Place::Token] {
            for s in [
                "",
                "plain",
                " lead and trail ",
                "a=b # c [d] e%f %41 %u0041",
                "line\nbreak\r\n and \t tab",
                "caf\u{e9} \u{1f600} \u{65e5}",
                "\u{85}\u{2028}\u{feff}x",
                "%",
                "%%",
            ] {
                let text = esc(s, place);
                assert!(!text.contains(['\n', '\r']), "{text:?}");
                assert_eq!(
                    unescape_str(&text).as_deref(),
                    Some(s),
                    "{s:?} via {text:?}"
                );
            }
        }
    }

    #[test]
    fn a_damaged_escape_is_refused() {
        for bad in [
            "%",
            "%4",
            "%zz",
            "%4g",
            "a%",
            "%u",
            "%u12",
            "%u12zz",
            "%uD800x%u",
        ] {
            assert_eq!(unescape_str(bad), None, "{bad:?}");
            assert_eq!(unescape_os(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_nul_is_refused_in_a_path() {
        assert_eq!(unescape_os("a%00b"), None);
        assert_eq!(unescape_os("a\0b"), None);
    }

    #[test]
    fn a_string_that_is_not_unicode_is_refused() {
        assert_eq!(unescape_str("%FF"), None);
        assert_eq!(unescape_str("%uD800"), None);
    }

    #[test]
    fn hex_digits_read_in_either_case() {
        assert_eq!(unescape_str("a%2fb").as_deref(), Some("a/b"));
        assert_eq!(unescape_str("%u00e9").as_deref(), Some("\u{e9}"));
    }

    #[test]
    fn paths_with_hostile_characters_round_trip() {
        for name in [
            "~/code/example",
            "/a path/with spaces/ and edges ",
            "/eq=uals/#hash/[brackets]/100%/%41/%u0041",
            "/caf\u{e9}/\u{65e5}\u{672c}/\u{1f600}/e\u{301}",
            "/new\nline/car\rriage/tab\tstop",
            "/\u{85}/\u{2028}/\u{2029}/\u{feff}",
            "C:\\Users\\example\\repo",
            " ",
            "%",
        ] {
            for place in [Place::EndOfLine, Place::Token] {
                let os = OsString::from(name);
                assert_eq!(round_trip_os(&os, place), os, "{name:?}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_paths_with_bytes_that_are_not_unicode_round_trip() {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        for bytes in [
            &b"/tmp/\xff\xfe"[..],
            b"\x80",
            b"/a\xc3(b",
            b"/\xed\xa0\x80surrogate",
            b"/\xf0\x9f\x98",
            b"/ok\xc3\xa9/\xe9",
            b"\x01\x02 \x1f\x7f",
        ] {
            let os = OsString::from_vec(bytes.to_vec());
            for place in [Place::EndOfLine, Place::Token] {
                let back = round_trip_os(&os, place);
                assert_eq!(back.as_bytes(), bytes, "{bytes:?}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_unix_byte_that_is_not_unicode_is_written_as_a_percent_escape() {
        use std::os::unix::ffi::OsStringExt;
        let mut out = String::new();
        escape_os(
            &OsString::from_vec(b"/a\xffb".to_vec()),
            Place::EndOfLine,
            &mut out,
        );
        assert_eq!(out, "/a%FFb");
    }

    #[cfg(windows)]
    #[test]
    fn windows_paths_with_unpaired_surrogates_round_trip() {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        for units in [
            vec![0x43u16, 0x3a, 0x5c, 0xd800],
            vec![0xdc00, 0x41],
            vec![0x41, 0xd800, 0xd800, 0xdc00, 0x42],
            vec![0xdbff, 0x20, 0xdfff],
            vec![0xd83d, 0xde00],
            vec![0xd83d, 0x41],
        ] {
            let os = OsString::from_wide(&units);
            for place in [Place::EndOfLine, Place::Token] {
                let back = round_trip_os(&os, place);
                assert_eq!(back.encode_wide().collect::<Vec<_>>(), units);
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_windows_unpaired_surrogate_is_written_as_a_unit_escape() {
        use std::os::windows::ffi::OsStringExt;
        let mut out = String::new();
        escape_os(
            &OsString::from_wide(&[0x61, 0xd800, 0x62]),
            Place::EndOfLine,
            &mut out,
        );
        assert_eq!(out, "a%uD800b");
    }
}
