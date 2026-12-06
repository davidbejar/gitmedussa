//! Reading attributes with `git check-attr`, which only reads `.gitattributes` files, the index
//! and `info/attributes`: it starts no program.

use std::io::{Read, Write};

use crate::error::{Error, Result};
use crate::git::Repository;

/// The words for errors of the attribute run.
const COMMAND: &str = "git check-attr";

/// The value of one attribute for one path, as `git check-attr` prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AttrValue {
    /// Not mentioned for this path.
    Unspecified,
    /// `-attr`.
    Unset,
    /// `attr` alone.
    Set,
    /// `attr=value`.
    Value(Vec<u8>),
}

impl AttrValue {
    fn parse(text: &[u8]) -> AttrValue {
        match text {
            b"unspecified" => AttrValue::Unspecified,
            b"unset" => AttrValue::Unset,
            b"set" => AttrValue::Set,
            other => AttrValue::Value(other.to_vec()),
        }
    }

    /// The value of `attr=value`, if that is what it is.
    pub(crate) fn value(&self) -> Option<&[u8]> {
        match self {
            AttrValue::Value(v) => Some(v),
            _ => None,
        }
    }
}

/// The attributes `names` of each of `paths`, in order: `result[i][j]` is attribute `j` of path
/// `i`. Paths go through stdin (`--stdin -z`), written by a thread of their own while the answer
/// is read, so any number of paths works without a deadlock.
pub(crate) fn check_attrs(
    repo: &Repository,
    names: &[&str],
    paths: &[&[u8]],
) -> Result<Vec<Vec<AttrValue>>> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut stream = repo
        .command()
        .args(["check-attr", "-z", "--stdin"])
        .args(names)
        .piped_stdin()
        .stream()?;
    let mut input = Vec::with_capacity(paths.iter().map(|p| p.len() + 1).sum());
    for path in paths {
        input.extend_from_slice(path);
        input.push(0);
    }
    let mut stdin = stream
        .take_stdin()
        .ok_or_else(|| Error::malformed_output(COMMAND, "no stdin"))?;
    let writer = std::thread::Builder::new()
        .name("check-attr-input".to_string())
        .spawn(move || {
            // A failed write shows up as a short answer or a failing exit below.
            let _ = stdin.write_all(&input);
        })
        .map_err(|e| Error::git_io(COMMAND, &e))?;
    let mut out = Vec::new();
    let read = stream.read_to_end(&mut out);
    let _ = writer.join();
    read.map_err(|e| Error::git_io(COMMAND, &e))?;
    stream.finish()?;
    parse(&out, names, paths)
}

/// Parses `<path> NUL <attribute> NUL <value> NUL` triples, checking that they come in the order
/// asked.
fn parse(out: &[u8], names: &[&str], paths: &[&[u8]]) -> Result<Vec<Vec<AttrValue>>> {
    let mut fields = out.split(|&b| b == 0);
    let mut result = Vec::with_capacity(paths.len());
    for path in paths {
        let mut values = Vec::with_capacity(names.len());
        for name in names {
            let (Some(got_path), Some(got_name), Some(value)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err(Error::malformed_output(COMMAND, "the answer is cut short"));
            };
            if got_path != *path || got_name != name.as_bytes() {
                return Err(Error::malformed_output(
                    COMMAND,
                    "the answer is not for the path or attribute asked",
                ));
            }
            values.push(AttrValue::parse(value));
        }
        result.push(values);
    }
    match (fields.next(), fields.next()) {
        (Some(b""), None) => Ok(result),
        _ => Err(Error::malformed_output(COMMAND, "more answers than asked")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triples_are_read_in_order() {
        let out = b"a.txt\0filter\0lfs\0a.txt\0text\0set\0b c\0filter\0unspecified\0\
                    b c\0text\0unset\0";
        let got = parse(out, &["filter", "text"], &[b"a.txt", b"b c"]).unwrap();
        assert_eq!(
            got,
            [
                vec![AttrValue::Value(b"lfs".to_vec()), AttrValue::Set],
                vec![AttrValue::Unspecified, AttrValue::Unset],
            ]
        );
        assert_eq!(got[0][0].value(), Some(&b"lfs"[..]));
    }

    #[test]
    fn short_mismatched_or_long_answers_are_errors() {
        let names = ["filter"];
        let paths: [&[u8]; 1] = [b"a"];
        assert!(parse(b"a\0filter\0", &names, &paths).is_err());
        assert!(parse(b"b\0filter\0x\0", &names, &paths).is_err());
        assert!(parse(b"a\0text\0x\0", &names, &paths).is_err());
        assert!(parse(b"a\0filter\0x\0a\0filter\0y\0", &names, &paths).is_err());
        assert!(parse(b"a\0filter\0x\0", &names, &paths).is_ok());
    }
}
