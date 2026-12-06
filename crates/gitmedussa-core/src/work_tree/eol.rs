//! What Git does to a working file's bytes on their way into the index, short of running a
//! filter: line endings (`core.autocrlf` and the `text`, `crlf` and `eol` attributes) and the
//! `ident` keyword. A port of `convert_attrs`, `crlf_to_git`, `has_crlf_in_index`,
//! `gather_stats`, `convert_is_binary` and `ident_to_git` from Git's `convert.c` (v2.31.0), so
//! that a diff of the file on disk against the index shows what `git diff` shows.

use crate::git::AutoCrlf;

use super::attrs::AttrValue;

/// What to do with CR LF on the way in, after the attributes and the config are combined
/// (`enum crlf_action` in `convert.c`, with `CRLF_TEXT` and `CRLF_UNDEFINED` already resolved).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Crlf {
    /// Leave the bytes alone.
    Binary,
    /// A text file: every CR LF becomes LF.
    Text,
    /// Guess: a file that looks like text, whose index blob has no CR LF, gets CR LF made LF.
    Auto,
}

/// The conversion of one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Conversion {
    pub(crate) crlf: Crlf,
    pub(crate) ident: bool,
}

/// `crlf_action` as `git_path_check_crlf` reads the `text` or `crlf` attribute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Undefined,
    Binary,
    Text,
    TextInput,
    TextCrlf,
    Auto,
    AutoInput,
    AutoCrlf,
}

fn check_crlf(value: &AttrValue) -> Action {
    match value {
        AttrValue::Set => Action::Text,
        AttrValue::Unset => Action::Binary,
        AttrValue::Unspecified => Action::Undefined,
        AttrValue::Value(v) if v == b"input" => Action::TextInput,
        AttrValue::Value(v) if v == b"auto" => Action::Auto,
        AttrValue::Value(_) => Action::Undefined,
    }
}

/// The conversion for a file with these attributes, as `convert_attrs` decides it.
pub(crate) fn conversion(
    text: &AttrValue,
    crlf: &AttrValue,
    eol: &AttrValue,
    ident: &AttrValue,
    autocrlf: AutoCrlf,
) -> Conversion {
    let mut action = check_crlf(text);
    if action == Action::Undefined {
        action = check_crlf(crlf);
    }
    if action != Action::Binary {
        let eol = eol.value();
        action = match (action, eol) {
            (Action::Auto, Some(b"lf")) => Action::AutoInput,
            (Action::Auto, Some(b"crlf")) => Action::AutoCrlf,
            (_, Some(b"lf")) => Action::TextInput,
            (_, Some(b"crlf")) => Action::TextCrlf,
            (action, _) => action,
        };
    }
    if action == Action::Undefined {
        action = match autocrlf {
            AutoCrlf::False => Action::Binary,
            AutoCrlf::True => Action::AutoCrlf,
            AutoCrlf::Input => Action::AutoInput,
        };
    }
    let crlf = match action {
        Action::Binary | Action::Undefined => Crlf::Binary,
        Action::Text | Action::TextInput | Action::TextCrlf => Crlf::Text,
        Action::Auto | Action::AutoInput | Action::AutoCrlf => Crlf::Auto,
    };
    Conversion {
        crlf,
        ident: matches!(ident, AttrValue::Set),
    }
}

/// `data` as Git would put it into the index. `index_blob` is what the index holds for the path
/// now (for a conflict, "ours"), `None` for an untracked file.
pub(crate) fn to_git(data: Vec<u8>, conversion: Conversion, index_blob: Option<&[u8]>) -> Vec<u8> {
    let data = crlf_to_git(data, conversion.crlf, index_blob);
    if conversion.ident {
        ident_to_git(data)
    } else {
        data
    }
}

/// Counts of a buffer, as `gather_stats` makes them.
#[derive(Debug, Default)]
struct Stats {
    nul: u64,
    lonecr: u64,
    lonelf: u64,
    crlf: u64,
    printable: u64,
    nonprintable: u64,
}

fn gather_stats(buf: &[u8]) -> Stats {
    let mut stats = Stats::default();
    let mut i = 0;
    while i < buf.len() {
        let c = buf[i];
        if c == b'\r' {
            if buf.get(i + 1) == Some(&b'\n') {
                stats.crlf += 1;
                i += 1;
            } else {
                stats.lonecr += 1;
            }
        } else if c == b'\n' {
            stats.lonelf += 1;
        } else if c == 127 {
            stats.nonprintable += 1;
        } else if c < 32 {
            match c {
                // BS, HT, ESC and FF
                0x08 | b'\t' | 0x1b | 0x0c => stats.printable += 1,
                0 => {
                    stats.nul += 1;
                    stats.nonprintable += 1;
                }
                _ => stats.nonprintable += 1,
            }
        } else {
            stats.printable += 1;
        }
        i += 1;
    }
    // A file ending in ^Z (an old DOS end of file) does not count it as non-printable.
    if buf.last() == Some(&0x1a) {
        stats.nonprintable = stats.nonprintable.saturating_sub(1);
    }
    stats
}

fn convert_is_binary(stats: &Stats) -> bool {
    stats.lonecr > 0 || stats.nul > 0 || (stats.printable >> 7) < stats.nonprintable
}

/// The index blob has CR LF and does not look binary: "safer autocrlf" then leaves the file
/// alone.
fn has_crlf_in_index(blob: Option<&[u8]>) -> bool {
    let Some(blob) = blob else {
        return false;
    };
    if blob.is_empty() || !blob.contains(&b'\r') {
        return false;
    }
    let stats = gather_stats(blob);
    !convert_is_binary(&stats) && stats.crlf > 0
}

fn crlf_to_git(data: Vec<u8>, crlf: Crlf, index_blob: Option<&[u8]>) -> Vec<u8> {
    if crlf == Crlf::Binary || data.is_empty() {
        return data;
    }
    let stats = gather_stats(&data);
    if stats.crlf == 0 {
        return data;
    }
    if crlf == Crlf::Auto && (convert_is_binary(&stats) || has_crlf_in_index(index_blob)) {
        return data;
    }
    let mut out = Vec::with_capacity(data.len());
    match crlf {
        // A guessed text file has no lone CR (it would look binary): every CR goes.
        Crlf::Auto => out.extend(data.iter().copied().filter(|&b| b != b'\r')),
        _ => {
            for (i, &b) in data.iter().enumerate() {
                if !(b == b'\r' && data.get(i + 1) == Some(&b'\n')) {
                    out.push(b);
                }
            }
        }
    }
    out
}

/// `$Id: anything$` becomes `$Id$`, unless a line ends before the closing `$`.
fn ident_to_git(data: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut src = &data[..];
    while let Some(dollar) = src.iter().position(|&b| b == b'$') {
        out.extend_from_slice(&src[..=dollar]);
        src = &src[dollar + 1..];
        if src.len() > 3 && src.starts_with(b"Id:") {
            let Some(close) = src[3..].iter().position(|&b| b == b'$') else {
                break;
            };
            if src[3..3 + close].contains(&b'\n') {
                continue;
            }
            out.extend_from_slice(b"Id$");
            src = &src[3 + close + 1..];
        }
    }
    out.extend_from_slice(src);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> AttrValue {
        AttrValue::Value(text.as_bytes().to_vec())
    }

    const U: AttrValue = AttrValue::Unspecified;

    #[test]
    fn attributes_and_autocrlf_decide_the_line_endings() {
        fn crlf(text: &AttrValue, crlf: &AttrValue, eol: &AttrValue, auto: AutoCrlf) -> Crlf {
            conversion(text, crlf, eol, &U, auto).crlf
        }
        assert_eq!(crlf(&U, &U, &U, AutoCrlf::False), Crlf::Binary);
        assert_eq!(crlf(&U, &U, &U, AutoCrlf::True), Crlf::Auto);
        assert_eq!(crlf(&U, &U, &U, AutoCrlf::Input), Crlf::Auto);
        assert_eq!(crlf(&AttrValue::Set, &U, &U, AutoCrlf::False), Crlf::Text);
        assert_eq!(
            crlf(&AttrValue::Unset, &U, &U, AutoCrlf::True),
            Crlf::Binary
        );
        assert_eq!(crlf(&value("auto"), &U, &U, AutoCrlf::False), Crlf::Auto);
        assert_eq!(
            crlf(&value("auto"), &U, &value("lf"), AutoCrlf::False),
            Crlf::Auto
        );
        assert_eq!(crlf(&U, &U, &value("crlf"), AutoCrlf::False), Crlf::Text);
        assert_eq!(crlf(&U, &AttrValue::Set, &U, AutoCrlf::False), Crlf::Text);
        assert_eq!(crlf(&U, &value("input"), &U, AutoCrlf::False), Crlf::Text);
        assert_eq!(
            crlf(&U, &AttrValue::Unset, &U, AutoCrlf::True),
            Crlf::Binary
        );
        // `text` wins over the legacy `crlf`.
        assert_eq!(
            crlf(&AttrValue::Unset, &AttrValue::Set, &U, AutoCrlf::True),
            Crlf::Binary
        );
        // `-text` is not turned into text by `eol`.
        assert_eq!(
            crlf(&AttrValue::Unset, &U, &value("lf"), AutoCrlf::False),
            Crlf::Binary
        );
        assert!(conversion(&U, &U, &U, &AttrValue::Set, AutoCrlf::False).ident);
        assert!(!conversion(&U, &U, &U, &value("x"), AutoCrlf::False).ident);
    }

    #[test]
    fn crlf_becomes_lf_as_git_decides() {
        assert_eq!(
            crlf_to_git(b"a\r\nb\r\n".to_vec(), Crlf::Text, None),
            b"a\nb\n"
        );
        assert_eq!(
            crlf_to_git(b"a\r\nb\r\n".to_vec(), Crlf::Auto, None),
            b"a\nb\n"
        );
        assert_eq!(
            crlf_to_git(b"a\r\nb\r\n".to_vec(), Crlf::Binary, None),
            b"a\r\nb\r\n"
        );
        // A lone CR: binary for the guess, and kept by `text`.
        assert_eq!(
            crlf_to_git(b"a\rb\r\n".to_vec(), Crlf::Auto, None),
            b"a\rb\r\n"
        );
        assert_eq!(
            crlf_to_git(b"a\rb\r\n".to_vec(), Crlf::Text, None),
            b"a\rb\n"
        );
        // CR LF already in the index: the guess leaves the file alone.
        assert_eq!(
            crlf_to_git(b"a\r\n".to_vec(), Crlf::Auto, Some(b"x\r\n")),
            b"a\r\n"
        );
        // A binary-looking index blob does not count.
        assert_eq!(
            crlf_to_git(b"a\r\n".to_vec(), Crlf::Auto, Some(b"\0\r\n")),
            b"a\n"
        );
    }

    #[test]
    fn the_binary_guess_follows_git() {
        assert!(convert_is_binary(&gather_stats(b"a\0b")));
        assert!(convert_is_binary(&gather_stats(b"a\rb")));
        assert!(!convert_is_binary(&gather_stats(b"plain text\r\n")));
        // One control byte in fewer than 128 printable ones is binary.
        let mut few = vec![b'a'; 100];
        few.push(0x01);
        assert!(convert_is_binary(&gather_stats(&few)));
        let mut many = vec![b'a'; 128];
        many.push(0x01);
        assert!(!convert_is_binary(&gather_stats(&many)));
        // A final ^Z is not counted.
        let mut dos = vec![b'a'; 10];
        dos.push(0x1a);
        assert!(!convert_is_binary(&gather_stats(&dos)));
    }

    #[test]
    fn ident_keywords_collapse() {
        assert_eq!(ident_to_git(b"x $Id: 123 $ y".to_vec()), b"x $Id$ y");
        assert_eq!(ident_to_git(b"$Id$ $Id: a$".to_vec()), b"$Id$ $Id$");
        assert_eq!(ident_to_git(b"$Id: a\nb $".to_vec()), b"$Id: a\nb $");
        assert_eq!(ident_to_git(b"$Id: unclosed".to_vec()), b"$Id: unclosed");
        assert_eq!(ident_to_git(b"no dollar".to_vec()), b"no dollar");
        assert_eq!(ident_to_git(b"$Id:".to_vec()), b"$Id:");
    }
}
