//! What `git cat-file --batch` and `--batch-check` say about an object, and how their header lines
//! are read.
//!
//! Both programs answer a request (an object id and a line feed) with one header line:
//!
//! - `<oid> <type> <size>` when the object exists (`--batch` then sends exactly `size` bytes and a
//!   line feed);
//! - `<oid> missing` when it does not.
//!
//! The oid in the reply is the one that was asked for. A reply for another one means the stream
//! has lost step with the requests, so it is an error, not a result.

use std::fmt;

use crate::oid::{ObjectId, OBJECT_ID_HEX_LEN};

/// The kind of a Git object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    /// File content.
    Blob,
    /// A folder listing.
    Tree,
    /// A commit.
    Commit,
    /// An annotated tag.
    Tag,
}

impl ObjectKind {
    /// The name Git uses for the kind (`blob`, `tree`, `commit`, `tag`).
    pub fn name(self) -> &'static str {
        match self {
            ObjectKind::Blob => "blob",
            ObjectKind::Tree => "tree",
            ObjectKind::Commit => "commit",
            ObjectKind::Tag => "tag",
        }
    }

    fn parse(text: &[u8]) -> Option<ObjectKind> {
        match text {
            b"blob" => Some(ObjectKind::Blob),
            b"tree" => Some(ObjectKind::Tree),
            b"commit" => Some(ObjectKind::Commit),
            b"tag" => Some(ObjectKind::Tag),
            _ => None,
        }
    }
}

impl fmt::Display for ObjectKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The kind and the size in bytes of an object that exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectInfo {
    /// What the object is.
    pub kind: ObjectKind,
    /// Its size in bytes, as Git stores it: no filter or line-ending conversion is applied.
    pub size: u64,
}

/// A header line, read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Header {
    /// `<oid> missing`.
    Missing,
    /// `<oid> <type> <size>`.
    Found(ObjectInfo),
}

/// Why a header line could not be accepted. Only built on the error path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeaderError {
    /// The line is longer than any header can be.
    TooLong,
    /// The line does not start with the id that was asked for.
    WrongObject,
    /// Not `<oid> missing` and not `<oid> <type> <size>`.
    Shape,
    /// The type is not blob, tree, commit or tag.
    UnknownType,
    /// The size is not a number that fits 64 bits.
    BadSize,
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            HeaderError::TooLong => "a reply header is longer than any header can be",
            HeaderError::WrongObject => "a reply header names another object than the request",
            HeaderError::Shape => {
                "a reply header is not \"<id> <type> <size>\" or \"<id> missing\""
            }
            HeaderError::UnknownType => "a reply header names an unknown object type",
            HeaderError::BadSize => "a reply header has a size that is not a number",
        })
    }
}

/// Longest header line, line feed excluded: 40 digits, a space, `commit`, a space and a size of
/// up to 20 digits come to 69; the rest is room for a longer word or two without ever reading an
/// unbounded line from a stream that has gone wrong.
pub(crate) const MAX_HEADER_LEN: usize = 128;

/// Reads one header line (without its line feed) that answers a request for `asked`.
pub(crate) fn parse_header(line: &[u8], asked: &ObjectId) -> Result<Header, HeaderError> {
    if line.len() > MAX_HEADER_LEN {
        return Err(HeaderError::TooLong);
    }
    let hex = asked.to_hex();
    let hex = hex.as_str().as_bytes();
    let Some(rest) = line.strip_prefix(hex) else {
        // A reply that starts with something that is not even a space-led word is a shape
        // error; one that is shaped right but names another object is a desync.
        return Err(
            if line.len() > OBJECT_ID_HEX_LEN && line[OBJECT_ID_HEX_LEN] == b' ' {
                HeaderError::WrongObject
            } else {
                HeaderError::Shape
            },
        );
    };
    let Some(rest) = rest.strip_prefix(b" ") else {
        return Err(HeaderError::Shape);
    };
    if rest == b"missing" {
        return Ok(Header::Missing);
    }
    let mut words = rest.split(|&b| b == b' ');
    let (Some(kind), Some(size), None) = (words.next(), words.next(), words.next()) else {
        return Err(HeaderError::Shape);
    };
    let kind = ObjectKind::parse(kind).ok_or(HeaderError::UnknownType)?;
    Ok(Header::Found(ObjectInfo {
        kind,
        size: parse_size(size)?,
    }))
}

/// Decimal digits only, at least one, at most 20, and a value that fits 64 bits.
fn parse_size(text: &[u8]) -> Result<u64, HeaderError> {
    if text.is_empty() || text.len() > 20 {
        return Err(HeaderError::BadSize);
    }
    let mut size: u64 = 0;
    for &b in text {
        if !b.is_ascii_digit() {
            return Err(HeaderError::BadSize);
        }
        size = size
            .checked_mul(10)
            .and_then(|s| s.checked_add(u64::from(b - b'0')))
            .ok_or(HeaderError::BadSize)?;
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(byte: u8) -> ObjectId {
        ObjectId::from_bytes([byte; 20])
    }

    fn line(id: &ObjectId, rest: &str) -> Vec<u8> {
        format!("{} {rest}", id.to_hex()).into_bytes()
    }

    #[test]
    fn a_found_header_has_a_kind_and_a_size() {
        let a = id(0xab);
        for (word, kind) in [
            ("blob", ObjectKind::Blob),
            ("tree", ObjectKind::Tree),
            ("commit", ObjectKind::Commit),
            ("tag", ObjectKind::Tag),
        ] {
            assert_eq!(
                parse_header(&line(&a, &format!("{word} 1234")), &a),
                Ok(Header::Found(ObjectInfo { kind, size: 1234 }))
            );
        }
    }

    #[test]
    fn a_size_of_zero_and_the_largest_size_are_numbers() {
        let a = id(1);
        assert_eq!(
            parse_header(&line(&a, "blob 0"), &a),
            Ok(Header::Found(ObjectInfo {
                kind: ObjectKind::Blob,
                size: 0
            }))
        );
        assert_eq!(
            parse_header(&line(&a, "blob 18446744073709551615"), &a),
            Ok(Header::Found(ObjectInfo {
                kind: ObjectKind::Blob,
                size: u64::MAX
            }))
        );
    }

    #[test]
    fn a_missing_header_is_a_result() {
        let a = id(2);
        assert_eq!(parse_header(&line(&a, "missing"), &a), Ok(Header::Missing));
    }

    #[test]
    fn a_reply_for_another_object_is_refused() {
        let (a, b) = (id(3), id(4));
        assert_eq!(
            parse_header(&line(&b, "blob 1"), &a),
            Err(HeaderError::WrongObject)
        );
        assert_eq!(
            parse_header(&line(&b, "missing"), &a),
            Err(HeaderError::WrongObject)
        );
    }

    #[test]
    fn a_header_of_the_wrong_shape_is_refused() {
        let a = id(5);
        for rest in ["blob", "blob 1 2", "blob  1", "ambiguous", "", " blob 1"] {
            assert_eq!(
                parse_header(&line(&a, rest), &a),
                Err(HeaderError::Shape),
                "{rest:?}"
            );
        }
        assert!(parse_header(&line(&a, "missing "), &a).is_err());
        assert_eq!(parse_header(b"hello world", &a), Err(HeaderError::Shape));
        assert_eq!(parse_header(b"", &a), Err(HeaderError::Shape));
        let mut no_space = a.to_hex().as_str().as_bytes().to_vec();
        no_space.extend_from_slice(b"blob");
        assert_eq!(parse_header(&no_space, &a), Err(HeaderError::Shape));
    }

    #[test]
    fn an_unknown_type_is_refused() {
        let a = id(6);
        for word in ["Blob", "object", "symlink", "dangling", ""] {
            assert_eq!(
                parse_header(&line(&a, &format!("{word} 1")), &a),
                Err(HeaderError::UnknownType),
                "{word:?}"
            );
        }
    }

    #[test]
    fn a_size_that_is_not_a_plain_number_is_refused() {
        let a = id(7);
        for size in [
            "-1",
            "+1",
            "1x",
            "0x10",
            "",
            "18446744073709551616",
            "000000000000000000001",
        ] {
            assert_eq!(
                parse_header(&line(&a, &format!("blob {size}")), &a),
                Err(HeaderError::BadSize),
                "{size:?}"
            );
        }
    }

    #[test]
    fn a_header_longer_than_any_header_is_refused_before_it_is_read() {
        let a = id(8);
        let long = line(&a, &format!("blob {}", "1".repeat(200)));
        assert_eq!(parse_header(&long, &a), Err(HeaderError::TooLong));
    }

    #[test]
    fn kinds_have_git_names() {
        assert_eq!(ObjectKind::Commit.to_string(), "commit");
        assert_eq!(ObjectKind::Blob.name(), "blob");
    }
}
