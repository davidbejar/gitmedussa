//! The Git object id: a 20-byte SHA-1 value.
//!
//! Produced by the commit loader (parsing `git log` output) and the Git engine, consumed by every
//! other package: the layout keys its lanes on it, the view shows its short form.
//!
//! # Limit: SHA-1 only
//!
//! Repositories that use the SHA-256 object format (64 hex digits) are out of scope for now.
//! Parsing a 64-digit id fails with [`ParseObjectIdError::Sha256Unsupported`], never with a
//! truncated or wrong id, and the Git engine reports such a repository as
//! `Error::UnsupportedRepository`. Supporting SHA-256 later means changing this one type.

use std::fmt;

/// Number of bytes in an object id.
pub const OBJECT_ID_LEN: usize = 20;
/// Number of hex digits in the full text form of an object id.
pub const OBJECT_ID_HEX_LEN: usize = 40;
/// Shortest short form the product shows, in hex digits.
pub const MIN_SHORT_HEX_LEN: usize = 7;

/// A 20-byte SHA-1 Git object id. Twenty bytes, no padding, `Copy`.
///
/// Produced by the commit loader and the Git engine; consumed by the layout, the view and the
/// stores. See the [module documentation](self) for the SHA-1 limit.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId([u8; OBJECT_ID_LEN]);

/// Why a text could not be parsed as an [`ObjectId`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseObjectIdError {
    /// The text has 64 characters: a SHA-256 id, which is not supported.
    Sha256Unsupported,
    /// The text is not 40 characters long; the field is the length found.
    BadLength(usize),
    /// The byte at `position` is not a hex digit.
    BadDigit {
        /// Offset of the offending byte.
        position: usize,
    },
}

/// The hex text of an [`ObjectId`] (full or short), kept on the stack: no allocation.
///
/// Produced by [`ObjectId::to_hex`] and [`ObjectId::short_hex`]; read it with [`Hex::as_str`] or
/// format it with `Display`. 41 bytes. The digits are lower case.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Hex {
    buf: [u8; OBJECT_ID_HEX_LEN],
    len: u8,
}

const DIGITS: &[u8; 16] = b"0123456789abcdef";

fn digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

impl ObjectId {
    /// Wraps 20 raw bytes.
    pub const fn from_bytes(bytes: [u8; OBJECT_ID_LEN]) -> ObjectId {
        ObjectId(bytes)
    }

    /// The 20 raw bytes.
    pub const fn as_bytes(&self) -> &[u8; OBJECT_ID_LEN] {
        &self.0
    }

    /// Parses 40 hex digits, upper or lower case.
    pub fn from_hex(text: &str) -> Result<ObjectId, ParseObjectIdError> {
        ObjectId::from_hex_bytes(text.as_bytes())
    }

    /// Parses 40 hex digits given as bytes (the loader reads `git log` output as bytes).
    pub fn from_hex_bytes(text: &[u8]) -> Result<ObjectId, ParseObjectIdError> {
        if text.len() == 2 * 32 {
            return Err(ParseObjectIdError::Sha256Unsupported);
        }
        if text.len() != OBJECT_ID_HEX_LEN {
            return Err(ParseObjectIdError::BadLength(text.len()));
        }
        let mut bytes = [0u8; OBJECT_ID_LEN];
        for (i, out) in bytes.iter_mut().enumerate() {
            let high =
                digit(text[2 * i]).ok_or(ParseObjectIdError::BadDigit { position: 2 * i })?;
            let low = digit(text[2 * i + 1]).ok_or(ParseObjectIdError::BadDigit {
                position: 2 * i + 1,
            })?;
            *out = (high << 4) | low;
        }
        Ok(ObjectId(bytes))
    }

    /// The full 40-digit lower-case hex text.
    pub fn to_hex(&self) -> Hex {
        self.short_hex(OBJECT_ID_HEX_LEN)
    }

    /// The first `len` hex digits, with `len` clamped to `7..=40`.
    pub fn short_hex(&self, len: usize) -> Hex {
        let len = len.clamp(MIN_SHORT_HEX_LEN, OBJECT_ID_HEX_LEN);
        let mut buf = [0u8; OBJECT_ID_HEX_LEN];
        for (i, byte) in self.0.iter().enumerate() {
            buf[2 * i] = DIGITS[usize::from(byte >> 4)];
            buf[2 * i + 1] = DIGITS[usize::from(byte & 0x0f)];
        }
        Hex {
            buf,
            len: len as u8,
        }
    }
}

impl Hex {
    /// The text.
    pub fn as_str(&self) -> &str {
        // The buffer only ever holds ASCII hex digits, so this cannot fail.
        std::str::from_utf8(&self.buf[..usize::from(self.len)]).unwrap_or_default()
    }
}

impl fmt::Display for ParseObjectIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseObjectIdError::Sha256Unsupported => {
                f.write_str("SHA-256 object ids (64 hex digits) are not supported")
            }
            ParseObjectIdError::BadLength(found) => {
                write!(f, "an object id has 40 hex digits, found {found}")
            }
            ParseObjectIdError::BadDigit { position } => {
                write!(
                    f,
                    "character {position} of the object id is not a hex digit"
                )
            }
        }
    }
}

impl std::error::Error for ParseObjectIdError {}

impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_hex().as_str())
    }
}

impl fmt::Debug for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObjectId({})", self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX: &str = "0123456789abcdef0123456789abcdef01234567";

    fn id() -> ObjectId {
        ObjectId::from_hex(HEX).unwrap()
    }

    #[test]
    fn an_object_id_is_twenty_bytes() {
        assert_eq!(std::mem::size_of::<ObjectId>(), 20);
        assert_eq!(std::mem::size_of::<Hex>(), 41);
    }

    #[test]
    fn parses_lower_case_hex() {
        let id = id();
        assert_eq!(id.as_bytes()[0], 0x01);
        assert_eq!(id.as_bytes()[1], 0x23);
        assert_eq!(id.as_bytes()[19], 0x67);
    }

    #[test]
    fn parses_upper_and_mixed_case_to_the_same_id() {
        let upper = ObjectId::from_hex(&HEX.to_uppercase()).unwrap();
        let mixed = ObjectId::from_hex("0123456789AbCdEf0123456789aBcDeF01234567").unwrap();
        assert_eq!(upper, id());
        assert_eq!(mixed, id());
    }

    #[test]
    fn parses_from_bytes() {
        assert_eq!(ObjectId::from_hex_bytes(HEX.as_bytes()).unwrap(), id());
    }

    #[test]
    fn rejects_wrong_lengths() {
        assert_eq!(
            ObjectId::from_hex(""),
            Err(ParseObjectIdError::BadLength(0))
        );
        assert_eq!(
            ObjectId::from_hex(&HEX[..39]),
            Err(ParseObjectIdError::BadLength(39))
        );
        let long = format!("{HEX}0");
        assert_eq!(
            ObjectId::from_hex(&long),
            Err(ParseObjectIdError::BadLength(41))
        );
    }

    #[test]
    fn rejects_a_non_hex_digit_and_names_its_position() {
        let mut bad = HEX.to_string();
        bad.replace_range(5..6, "g");
        assert_eq!(
            ObjectId::from_hex(&bad),
            Err(ParseObjectIdError::BadDigit { position: 5 })
        );
        let mut multibyte = HEX.to_string();
        multibyte.replace_range(39..40, "\u{e9}");
        assert!(ObjectId::from_hex(&multibyte).is_err());
    }

    #[test]
    fn a_sha256_length_is_reported_as_unsupported() {
        let sha256 = "a".repeat(64);
        assert_eq!(
            ObjectId::from_hex(&sha256),
            Err(ParseObjectIdError::Sha256Unsupported)
        );
    }

    #[test]
    fn formats_the_full_hex_in_lower_case() {
        let id = ObjectId::from_hex(&HEX.to_uppercase()).unwrap();
        assert_eq!(id.to_hex().as_str(), HEX);
        assert_eq!(id.to_string(), HEX);
        assert_eq!(format!("{}", id.to_hex()), HEX);
    }

    #[test]
    fn formats_a_short_hex_clamped_to_seven_through_forty() {
        let id = id();
        assert_eq!(id.short_hex(7).as_str(), &HEX[..7]);
        assert_eq!(id.short_hex(12).as_str(), &HEX[..12]);
        assert_eq!(id.short_hex(0).as_str(), &HEX[..7]);
        assert_eq!(id.short_hex(3).as_str(), &HEX[..7]);
        assert_eq!(id.short_hex(40).as_str(), HEX);
        assert_eq!(id.short_hex(1000).as_str(), HEX);
    }

    #[test]
    fn error_messages_are_readable() {
        assert_eq!(
            ParseObjectIdError::BadLength(39).to_string(),
            "an object id has 40 hex digits, found 39"
        );
        assert_eq!(
            ParseObjectIdError::BadDigit { position: 5 }.to_string(),
            "character 5 of the object id is not a hex digit"
        );
        assert_eq!(
            ParseObjectIdError::Sha256Unsupported.to_string(),
            "SHA-256 object ids (64 hex digits) are not supported"
        );
    }

    #[test]
    fn debug_shows_the_hex() {
        assert_eq!(format!("{:?}", id()), format!("ObjectId({HEX})"));
    }
}
