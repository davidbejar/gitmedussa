//! The snapshot: a compact, immutable, struct-of-arrays copy of a history plus its lane layout,
//! and its binary file format.
//!
//! See `README.md`, "Snapshot file format", for the byte layout.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use crate::history::{push_hex, CommitRecord, ObjectId, RefKind};
use crate::layout::{Graph, Layout, DEFAULT_CHECKPOINT_INTERVAL};

/// File magic, the first 8 bytes of every snapshot file.
pub const MAGIC: [u8; 8] = *b"GMPROBE\0";
/// Current file format version. Files with any other version are rejected.
pub const FORMAT_VERSION: u32 = 1;
/// Size of the fixed header in bytes.
pub const HEADER_LEN: usize = 80;
/// Number of avatar colours. An author's colour index is in `0..AVATAR_COLORS`.
pub const AVATAR_COLORS: u8 = 8;

/// The kind of a ref chip drawn left of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChipKind {
    /// Detached `HEAD`.
    Head = 0,
    /// Local branch (possibly also present on a remote, see [`RefChip::on_remote`]).
    Branch = 1,
    /// Remote-tracking branch with no local branch of the same name on this commit.
    Remote = 2,
    /// Tag.
    Tag = 3,
}

impl ChipKind {
    fn from_u8(v: u8) -> Option<ChipKind> {
        match v {
            0 => Some(ChipKind::Head),
            1 => Some(ChipKind::Branch),
            2 => Some(ChipKind::Remote),
            3 => Some(ChipKind::Tag),
            _ => None,
        }
    }
}

/// One ref chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RefChip<'a> {
    /// What the chip is.
    pub kind: ChipKind,
    /// Display name: `main`, `origin/feature/x`, `v1.2`, `HEAD`.
    pub name: &'a str,
    /// The checked-out branch (`HEAD` points at it).
    pub is_head: bool,
    /// For a local branch: a remote-tracking branch with the same name points at the same
    /// commit (its own chip is then omitted, as in the mockup).
    pub on_remote: bool,
}

const FLAG_HEAD: u8 = 1;
const FLAG_ON_REMOTE: u8 = 2;

/// Why a snapshot file could not be loaded.
#[derive(Debug)]
pub enum SnapshotError {
    /// Reading the file failed.
    Io(std::io::Error),
    /// The file does not start with [`MAGIC`].
    BadMagic,
    /// The file has a format version this build does not read.
    UnsupportedVersion(u32),
    /// The file is shorter than its header says.
    Truncated,
    /// The file is longer than its header says.
    TrailingBytes,
    /// A section is inconsistent; the text says which.
    Corrupt(&'static str),
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SnapshotError::Io(e) => write!(f, "cannot read snapshot: {e}"),
            SnapshotError::BadMagic => write!(f, "not a probe snapshot file (bad magic)"),
            SnapshotError::UnsupportedVersion(v) => {
                write!(f, "snapshot format version {v} is not supported (this build reads {FORMAT_VERSION})")
            }
            SnapshotError::Truncated => write!(f, "snapshot file is truncated"),
            SnapshotError::TrailingBytes => write!(f, "snapshot file has unexpected trailing bytes"),
            SnapshotError::Corrupt(what) => write!(f, "snapshot file is corrupt: {what}"),
        }
    }
}

impl std::error::Error for SnapshotError {}

impl From<std::io::Error> for SnapshotError {
    fn from(e: std::io::Error) -> Self {
        SnapshotError::Io(e)
    }
}

/// An immutable history plus layout, ready for the row API.
///
/// Rows are numbered from 0 (the top of the graph) in the walk order the snapshot was built with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub(crate) hash_len: u8,
    pub(crate) ids: Vec<u8>,
    pub(crate) graph: Graph,
    pub(crate) author_of: Vec<u32>,
    pub(crate) time: Vec<i64>,
    pub(crate) tz: Vec<i16>,
    pub(crate) subject_start: Vec<u32>,
    pub(crate) subjects: String,
    /// `2 * authors + 1` offsets into `author_text`: name `i` then email `i`.
    pub(crate) author_start: Vec<u32>,
    pub(crate) author_text: String,
    pub(crate) chip_row: Vec<u32>,
    pub(crate) chip_kind: Vec<u8>,
    pub(crate) chip_flags: Vec<u8>,
    pub(crate) chip_name_start: Vec<u32>,
    pub(crate) chip_names: String,
    pub(crate) layout: Layout,
    pub(crate) reference_time: i64,
    pub(crate) dropped_parents: u32,
    // Derived on build and load, never stored.
    pub(crate) initials_start: Vec<u32>,
    pub(crate) initials: String,
    pub(crate) avatar: Vec<u8>,
}

/// Collects [`CommitRecord`]s in walk order and turns them into a [`Snapshot`].
#[derive(Default)]
pub struct SnapshotBuilder {
    index: HashMap<ObjectId, u32>,
    ids: Vec<ObjectId>,
    parent_start: Vec<u32>,
    parent_ids: Vec<ObjectId>,
    author_of: Vec<u32>,
    authors: HashMap<(String, String), u32>,
    author_list: Vec<(String, String)>,
    time: Vec<i64>,
    tz: Vec<i16>,
    subject_start: Vec<u32>,
    subjects: String,
    refs: Vec<(u32, crate::history::RefName)>,
}

impl SnapshotBuilder {
    /// An empty builder.
    pub fn new() -> SnapshotBuilder {
        SnapshotBuilder::default()
    }

    /// Adds the next commit in walk order. A commit id seen before is ignored.
    pub fn push(&mut self, record: CommitRecord) {
        let _ = record;
        todo!("SnapshotBuilder::push")
    }

    /// Number of commits pushed so far.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// True when nothing was pushed.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Resolves parents to rows, builds the ref chips and runs the lane layout with a checkpoint
    /// every `interval` rows. Parents that are not part of the walk (shallow history, or refs
    /// outside the walked set) are dropped and counted in [`Snapshot::dropped_parents`].
    pub fn finish(self, interval: u32) -> Snapshot {
        let _ = interval;
        todo!("SnapshotBuilder::finish")
    }
}

impl Snapshot {
    /// Builds a snapshot from records in walk order, with the default checkpoint interval.
    pub fn from_records(records: impl IntoIterator<Item = CommitRecord>) -> Snapshot {
        let mut b = SnapshotBuilder::new();
        for r in records {
            b.push(r);
        }
        b.finish(DEFAULT_CHECKPOINT_INTERVAL)
    }

    /// Number of rows (commits).
    pub fn row_count(&self) -> u32 {
        self.time.len() as u32
    }

    /// Object id length in bytes (20 for SHA-1, 32 for SHA-256).
    pub fn hash_len(&self) -> usize {
        self.hash_len as usize
    }

    /// Raw object id of `row`.
    pub fn id(&self, row: u32) -> &[u8] {
        let h = self.hash_len as usize;
        &self.ids[row as usize * h..(row as usize + 1) * h]
    }

    /// Full hexadecimal id of `row`.
    pub fn sha_hex(&self, row: u32) -> String {
        let mut s = String::with_capacity(self.hash_len as usize * 2);
        push_hex(&mut s, self.id(row));
        s
    }

    /// Parent rows of `row`, first parent first.
    pub fn parents(&self, row: u32) -> &[u32] {
        self.graph.parents(row)
    }

    /// Subject line of `row`.
    pub fn subject(&self, row: u32) -> &str {
        let r = row as usize;
        &self.subjects[self.subject_start[r] as usize..self.subject_start[r + 1] as usize]
    }

    /// Author index of `row` (into [`Snapshot::author_name`] and friends).
    pub fn author_of(&self, row: u32) -> u32 {
        self.author_of[row as usize]
    }

    /// Number of distinct authors (name and email pairs).
    pub fn author_count(&self) -> u32 {
        (self.author_start.len().saturating_sub(1) / 2) as u32
    }

    /// Name of author `author`.
    pub fn author_name(&self, author: u32) -> &str {
        self.author_field(author as usize * 2)
    }

    /// Email of author `author`.
    pub fn author_email(&self, author: u32) -> &str {
        self.author_field(author as usize * 2 + 1)
    }

    /// One- or two-letter initials of author `author`, for the avatar placeholder.
    pub fn author_initials(&self, author: u32) -> &str {
        let a = author as usize;
        &self.initials[self.initials_start[a] as usize..self.initials_start[a + 1] as usize]
    }

    /// Stable avatar colour index of author `author`, in `0..AVATAR_COLORS` (from the email).
    pub fn avatar_color(&self, author: u32) -> u8 {
        self.avatar[author as usize]
    }

    fn author_field(&self, i: usize) -> &str {
        &self.author_text[self.author_start[i] as usize..self.author_start[i + 1] as usize]
    }

    /// Author time of `row`, seconds since the Unix epoch.
    pub fn author_time(&self, row: u32) -> i64 {
        self.time[row as usize]
    }

    /// Author UTC offset of `row` in minutes.
    pub fn author_tz_minutes(&self, row: u32) -> i16 {
        self.tz[row as usize]
    }

    /// Ref chips of `row`, in display order: detached HEAD, checked-out branch, other local
    /// branches, remote branches, tags; by name within a kind.
    pub fn chips(&self, row: u32) -> impl Iterator<Item = RefChip<'_>> + '_ {
        let a = self.chip_row.partition_point(|&r| r < row);
        let b = self.chip_row.partition_point(|&r| r <= row);
        (a..b).map(move |i| self.chip(i))
    }

    pub(crate) fn chip_range(&self, row: u32) -> std::ops::Range<usize> {
        let a = self.chip_row.partition_point(|&r| r < row);
        let b = a + self.chip_row[a..].partition_point(|&r| r <= row);
        a..b
    }

    pub(crate) fn chip(&self, i: usize) -> RefChip<'_> {
        let flags = self.chip_flags[i];
        RefChip {
            kind: ChipKind::from_u8(self.chip_kind[i]).unwrap_or(ChipKind::Branch),
            name: &self.chip_names[self.chip_name_start[i] as usize..self.chip_name_start[i + 1] as usize],
            is_head: flags & FLAG_HEAD != 0,
            on_remote: flags & FLAG_ON_REMOTE != 0,
        }
    }

    /// Total number of ref chips.
    pub fn chip_count(&self) -> usize {
        self.chip_row.len()
    }

    /// The parent graph (row indices).
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// The lane layout.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Number of lane columns the whole graph needs (its widest row).
    pub fn lane_width(&self) -> u16 {
        self.layout.width()
    }

    /// The time relative dates are measured from by default: the newest author time in the
    /// snapshot. Using it (instead of the clock) makes both probes print identical dates.
    pub fn reference_time(&self) -> i64 {
        self.reference_time
    }

    /// Parent links dropped while building because the parent was not part of the walk.
    pub fn dropped_parents(&self) -> u32 {
        self.dropped_parents
    }

    /// Heap bytes held by the snapshot, all arrays and text included.
    pub fn heap_bytes(&self) -> usize {
        self.heap_bytes_without_text() + self.text_bytes()
    }

    /// Heap bytes of the text arenas (subjects, author names and emails, chip names, initials).
    pub fn text_bytes(&self) -> usize {
        self.subjects.capacity() + self.author_text.capacity() + self.chip_names.capacity() + self.initials.capacity()
    }

    /// Heap bytes of everything except the text arenas.
    pub fn heap_bytes_without_text(&self) -> usize {
        self.ids.capacity()
            + (self.graph.offsets().len() + self.graph.parent_rows().len()) * 4
            + self.author_of.capacity() * 4
            + self.time.capacity() * 8
            + self.tz.capacity() * 2
            + self.subject_start.capacity() * 4
            + self.author_start.capacity() * 4
            + self.chip_row.capacity() * 4
            + self.chip_kind.capacity()
            + self.chip_flags.capacity()
            + self.chip_name_start.capacity() * 4
            + self.layout.heap_bytes()
            + self.initials_start.capacity() * 4
            + self.avatar.capacity()
    }

    /// Serialises the snapshot to bytes in the file format.
    pub fn to_bytes(&self) -> Vec<u8> {
        todo!("Snapshot::to_bytes")
    }

    /// Writes the snapshot to `path`.
    pub fn save(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        std::fs::write(path, self.to_bytes())
    }

    /// Parses and fully validates a snapshot from bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Snapshot, SnapshotError> {
        let _ = bytes;
        todo!("Snapshot::from_bytes")
    }

    /// Loads a snapshot file with one read, then decodes and validates it.
    pub fn load(path: impl AsRef<Path>) -> Result<Snapshot, SnapshotError> {
        let bytes = std::fs::read(path)?;
        Snapshot::from_bytes(&bytes)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::history::RefName;

    pub(crate) fn id(n: u32) -> ObjectId {
        ObjectId::from_hex(format!("{:08x}{:032x}", n, n as u64 * 0x9E37_79B9).as_bytes()).unwrap()
    }

    pub(crate) fn rec(n: u32, parents: &[u32], author: &str, subject: &str) -> CommitRecord {
        CommitRecord {
            id: id(n),
            parents: parents.iter().map(|&p| id(p)).collect(),
            author_name: author.to_string(),
            author_email: format!("{}@example.com", author.to_lowercase().replace(' ', ".")),
            author_time: 1_700_000_000 - n as i64 * 60,
            author_tz_minutes: 60,
            subject: subject.to_string(),
            refs: Vec::new(),
        }
    }

    /// A small history: merge, branch, tags, a remote, unusual text.
    pub(crate) fn sample() -> Snapshot {
        let mut r0 = rec(0, &[1, 2], "Ada Lovelace", "Merge branch 'feature' into main");
        r0.refs = vec![
            RefName { kind: RefKind::LocalBranch, name: "main".into(), is_head: true },
            RefName::new(RefKind::RemoteBranch, "origin/main"),
            RefName::new(RefKind::Tag, "v2.0"),
        ];
        let r1 = rec(1, &[3], "Grace Hopper", "Fix the parser \u{fffd} for caf\u{e9} input");
        let mut r2 = rec(2, &[3], "Ada Lovelace", "Add feature");
        r2.refs = vec![RefName::new(RefKind::LocalBranch, "feature")];
        let mut r3 = rec(3, &[], "Zoë Ångström-Øberg", "Initial commit");
        r3.refs = vec![RefName::new(RefKind::Tag, "v1.0"), RefName::new(RefKind::DetachedHead, "HEAD")];
        Snapshot::from_records([r0, r1, r2, r3])
    }

    #[test]
    fn builder_maps_parents_to_rows_and_interns_authors() {
        let s = sample();
        assert_eq!(s.row_count(), 4);
        assert_eq!(s.parents(0), &[1, 2]);
        assert_eq!(s.parents(1), &[3]);
        assert_eq!(s.parents(3), &[] as &[u32]);
        assert_eq!(s.author_count(), 3);
        // First-seen order.
        assert_eq!(s.author_name(0), "Ada Lovelace");
        assert_eq!(s.author_name(1), "Grace Hopper");
        assert_eq!(s.author_email(2), "zoë.ångström-øberg@example.com");
        assert_eq!(s.author_of(2), 0);
        assert_eq!(s.subject(1), "Fix the parser \u{fffd} for caf\u{e9} input");
        assert_eq!(s.sha_hex(2), id(2).to_hex());
        assert_eq!(s.author_time(3), 1_700_000_000 - 180);
        assert_eq!(s.author_tz_minutes(3), 60);
        assert_eq!(s.reference_time(), 1_700_000_000);
        assert_eq!(s.lane_width(), 2);
        assert_eq!(s.layout().lanes(), &[0, 0, 1, 0]);
    }

    #[test]
    fn builder_drops_parents_missing_from_the_walk() {
        let s = Snapshot::from_records([rec(0, &[1, 7], "A", "x"), rec(1, &[9], "A", "y")]);
        assert_eq!(s.parents(0), &[1]);
        assert_eq!(s.parents(1), &[] as &[u32]);
        assert_eq!(s.dropped_parents(), 2);
    }

    #[test]
    fn chips_are_collapsed_and_ordered() {
        let mut r = rec(0, &[], "A", "x");
        r.refs = vec![
            RefName::new(RefKind::Tag, "v1"),
            RefName::new(RefKind::RemoteBranch, "origin/main"),
            RefName::new(RefKind::LocalBranch, "zeta"),
            RefName { kind: RefKind::LocalBranch, name: "main".into(), is_head: true },
            RefName::new(RefKind::LocalBranch, "feature"),
            RefName::new(RefKind::RemoteBranch, "upstream/main"),
            RefName::new(RefKind::RemoteBranch, "origin/feature-x"),
            RefName::new(RefKind::Tag, "v0"),
        ];
        let s = Snapshot::from_records([r]);
        let chips: Vec<_> = s.chips(0).map(|c| (c.kind, c.name.to_string(), c.is_head, c.on_remote)).collect();
        assert_eq!(
            chips,
            vec![
                (ChipKind::Branch, "main".to_string(), true, true),
                (ChipKind::Branch, "feature".to_string(), false, false),
                (ChipKind::Branch, "zeta".to_string(), false, false),
                (ChipKind::Remote, "origin/feature-x".to_string(), false, false),
                (ChipKind::Tag, "v0".to_string(), false, false),
                (ChipKind::Tag, "v1".to_string(), false, false),
            ]
        );
        let s = sample();
        let chips: Vec<_> = s.chips(3).map(|c| (c.kind, c.name)).collect();
        assert_eq!(chips, vec![(ChipKind::Head, "HEAD"), (ChipKind::Tag, "v1.0")]);
        assert_eq!(s.chips(1).count(), 0);
        assert_eq!(s.chip_count(), 5);
    }

    #[test]
    fn initials_and_avatar_colours() {
        let s = sample();
        assert_eq!(s.author_initials(0), "AL");
        assert_eq!(s.author_initials(2), "ZÅ");
        for a in 0..s.author_count() {
            assert!(s.avatar_color(a) < AVATAR_COLORS);
        }
        let single = Snapshot::from_records([rec(0, &[], "nightowl", "x"), rec(1, &[], "  ", "y")]);
        assert_eq!(single.author_initials(0), "N");
        assert_eq!(single.author_initials(1), "?");
        // The colour depends on the email only, so it is the same in every snapshot.
        let again = Snapshot::from_records([rec(5, &[], "Grace Hopper", "z")]);
        assert_eq!(again.avatar_color(0), s.avatar_color(1));
    }

    #[test]
    fn save_and_load_round_trip() {
        let s = sample();
        let bytes = s.to_bytes();
        assert_eq!(&bytes[..8], &MAGIC);
        let back = Snapshot::from_bytes(&bytes).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.to_bytes(), bytes);

        // Through a file, too.
        let path = std::env::temp_dir().join(format!("probe-core-snap-{}.bin", std::process::id()));
        s.save(&path).unwrap();
        let loaded = Snapshot::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, s);
    }

    #[test]
    fn round_trip_with_sha256_ids_and_empty_history() {
        let mut r = rec(0, &[], "A", "x");
        r.id = ObjectId::from_hex("ab".repeat(32).as_bytes()).unwrap();
        let s = Snapshot::from_records([r]);
        assert_eq!(s.hash_len(), 32);
        assert_eq!(Snapshot::from_bytes(&s.to_bytes()).unwrap(), s);

        let empty = Snapshot::from_records([]);
        assert_eq!(empty.row_count(), 0);
        assert_eq!(Snapshot::from_bytes(&empty.to_bytes()).unwrap(), empty);
    }

    #[test]
    fn load_rejects_bad_and_old_headers() {
        let bytes = sample().to_bytes();
        let mut bad = bytes.clone();
        bad[0] = b'X';
        assert!(matches!(Snapshot::from_bytes(&bad), Err(SnapshotError::BadMagic)));
        for v in [0u32, 2, 99] {
            let mut old = bytes.clone();
            old[8..12].copy_from_slice(&v.to_le_bytes());
            assert!(matches!(Snapshot::from_bytes(&old), Err(SnapshotError::UnsupportedVersion(x)) if x == v));
        }
        assert!(matches!(Snapshot::from_bytes(&bytes[..10]), Err(SnapshotError::Truncated)));
        for cut in [HEADER_LEN, HEADER_LEN + 7, bytes.len() - 1] {
            assert!(matches!(Snapshot::from_bytes(&bytes[..cut]), Err(SnapshotError::Truncated)), "cut {cut}");
        }
        let mut long = bytes.clone();
        long.push(0);
        assert!(matches!(Snapshot::from_bytes(&long), Err(SnapshotError::TrailingBytes)));
        let mut hl = bytes.clone();
        hl[12] = 21;
        assert!(matches!(Snapshot::from_bytes(&hl), Err(SnapshotError::Corrupt(_))));
    }

    #[test]
    fn load_rejects_corrupt_sections() {
        // A parent above its child.
        let mut s = sample();
        s.graph = Graph::from_lists(&[vec![1, 2], vec![0], vec![3], vec![]]);
        assert!(matches!(Snapshot::from_bytes(&s.to_bytes()), Err(SnapshotError::Corrupt(_))));
        // Invalid UTF-8 in the subject arena.
        let s = sample();
        let mut bytes = s.to_bytes();
        let at = find(&bytes, b"Initial commit");
        bytes[at] = 0xFF;
        assert!(matches!(Snapshot::from_bytes(&bytes), Err(SnapshotError::Corrupt(_))));
        // Author index out of range.
        let mut s = sample();
        s.author_of[1] = 99;
        assert!(matches!(Snapshot::from_bytes(&s.to_bytes()), Err(SnapshotError::Corrupt(_))));
        // Chip on a row that does not exist.
        let mut s = sample();
        *s.chip_row.last_mut().unwrap() = 50;
        assert!(matches!(Snapshot::from_bytes(&s.to_bytes()), Err(SnapshotError::Corrupt(_))));
        // Lane outside the stored width.
        let mut s = sample();
        let (st, sl) = s.layout.checkpoint_parts();
        let (st, sl) = (st.to_vec(), sl.to_vec());
        let mut lanes = s.layout.lanes().to_vec();
        lanes[2] = 40;
        s.layout = Layout::from_parts(lanes, s.layout.interval(), st, sl, s.layout.width(), 8).unwrap();
        assert!(matches!(Snapshot::from_bytes(&s.to_bytes()), Err(SnapshotError::Corrupt(_))));
    }

    fn find(hay: &[u8], needle: &[u8]) -> usize {
        hay.windows(needle.len()).position(|w| w == needle).unwrap()
    }

    #[test]
    fn well_under_100_bytes_per_commit_without_text() {
        let n = 20_000u32;
        let records = (0..n).map(|i| {
            let mut ps = Vec::new();
            if i + 1 < n {
                ps.push(i + 1);
            }
            if i % 7 == 0 && i + 5 < n {
                ps.push(i + 5);
            }
            rec(i, &ps, ["A B", "C D", "E F"][i as usize % 3], "Some subject line of typical length here")
        });
        let s = Snapshot::from_records(records);
        let per_commit = s.heap_bytes_without_text() as f64 / n as f64;
        assert!(per_commit < 60.0, "{per_commit} bytes per commit");
    }
}
