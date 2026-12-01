//! Plain records describing one commit as read from Git, before it becomes part of a snapshot.

use std::fmt;

/// A Git object id: 20 bytes (SHA-1) or 32 bytes (SHA-256).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId {
    len: u8,
    bytes: [u8; 32],
}

impl ObjectId {
    /// Parses 40 or 64 hexadecimal digits (either case).
    pub fn from_hex(hex: &[u8]) -> Option<ObjectId> {
        if hex.len() != 40 && hex.len() != 64 {
            return None;
        }
        let mut id = ObjectId {
            len: (hex.len() / 2) as u8,
            bytes: [0; 32],
        };
        for (i, pair) in hex.chunks_exact(2).enumerate() {
            id.bytes[i] = (nibble(pair[0])? << 4) | nibble(pair[1])?;
        }
        Some(id)
    }

    /// Builds an id from raw bytes (20 or 32 of them).
    pub fn from_bytes(raw: &[u8]) -> Option<ObjectId> {
        if raw.len() != 20 && raw.len() != 32 {
            return None;
        }
        let mut id = ObjectId {
            len: raw.len() as u8,
            bytes: [0; 32],
        };
        id.bytes[..raw.len()].copy_from_slice(raw);
        Some(id)
    }

    /// The raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    /// Lowercase hexadecimal form.
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(self.len as usize * 2);
        push_hex(&mut s, self.as_bytes());
        s
    }
}

impl fmt::Debug for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObjectId({})", self.to_hex())
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

pub(crate) fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Appends the lowercase hex form of `bytes` to `out`.
pub(crate) fn push_hex(out: &mut String, bytes: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 15) as usize] as char);
    }
}

/// What kind of reference points at a commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RefKind {
    /// `HEAD` when it is detached (points straight at a commit).
    DetachedHead,
    /// A local branch, `refs/heads/<name>`.
    LocalBranch,
    /// A remote-tracking branch, `refs/remotes/<remote>/<name>`.
    RemoteBranch,
    /// A tag, `refs/tags/<name>` (annotated tags are attached to the commit they point at).
    Tag,
}

/// One reference attached to a commit.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RefName {
    /// Kind of reference.
    pub kind: RefKind,
    /// Short name: `main`, `origin/main`, `v1.0`, or `HEAD`.
    pub name: String,
    /// True for the local branch that `HEAD` points at.
    pub is_head: bool,
}

impl RefName {
    /// Convenience constructor.
    pub fn new(kind: RefKind, name: &str) -> RefName {
        RefName {
            kind,
            name: name.to_string(),
            is_head: false,
        }
    }
}

/// One commit as read from Git. Text fields are UTF-8; invalid bytes were replaced with U+FFFD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitRecord {
    /// The commit id.
    pub id: ObjectId,
    /// Parent ids, first parent first.
    pub parents: Vec<ObjectId>,
    /// Author name.
    pub author_name: String,
    /// Author email.
    pub author_email: String,
    /// Author time, seconds since the Unix epoch.
    pub author_time: i64,
    /// Author's UTC offset in minutes (for example +60 for `+0100`).
    pub author_tz_minutes: i16,
    /// First line of the message (Git's `%s`: the paragraph joined into one line).
    pub subject: String,
    /// References pointing at this commit.
    pub refs: Vec<RefName>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_id_hex_round_trip_and_rejects_bad_input() {
        let hex = "0123456789abcdefABCDEF0123456789abcdef01";
        let id = ObjectId::from_hex(hex.as_bytes()).unwrap();
        assert_eq!(id.to_hex(), hex.to_lowercase());
        assert_eq!(id.as_bytes().len(), 20);
        let long = "ab".repeat(32);
        assert_eq!(
            ObjectId::from_hex(long.as_bytes())
                .unwrap()
                .as_bytes()
                .len(),
            32
        );
        assert!(ObjectId::from_hex(b"abc").is_none());
        assert!(ObjectId::from_hex("g".repeat(40).as_bytes()).is_none());
        assert_eq!(ObjectId::from_bytes(id.as_bytes()), Some(id));
    }
}
