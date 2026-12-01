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
            SnapshotError::TrailingBytes => {
                write!(f, "snapshot file has unexpected trailing bytes")
            }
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
        if self.index.contains_key(&record.id) {
            return;
        }
        let row = self.ids.len() as u32;
        if let Some(first) = self.ids.first() {
            assert_eq!(
                first.as_bytes().len(),
                record.id.as_bytes().len(),
                "mixed object id lengths"
            );
        }
        self.index.insert(record.id, row);
        self.ids.push(record.id);
        if self.parent_start.is_empty() {
            self.parent_start.push(0);
            self.subject_start.push(0);
        }
        self.parent_ids.extend_from_slice(&record.parents);
        self.parent_start.push(self.parent_ids.len() as u32);
        let key = (record.author_name, record.author_email);
        let author = match self.authors.get(&key) {
            Some(&a) => a,
            None => {
                let a = self.author_list.len() as u32;
                self.author_list.push(key.clone());
                self.authors.insert(key, a);
                a
            }
        };
        self.author_of.push(author);
        self.time.push(record.author_time);
        self.tz.push(record.author_tz_minutes);
        self.subjects.push_str(&record.subject);
        self.subject_start.push(self.subjects.len() as u32);
        for r in record.refs {
            self.refs.push((row, r));
        }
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
        self.finish_timed(interval).0
    }

    /// [`SnapshotBuilder::finish`], also returning the time spent in the lane layout.
    pub fn finish_timed(self, interval: u32) -> (Snapshot, std::time::Duration) {
        let n = self.ids.len();
        let hash_len = self.ids.first().map(|i| i.as_bytes().len()).unwrap_or(20) as u8;
        let mut ids = Vec::with_capacity(n * hash_len as usize);
        for id in &self.ids {
            ids.extend_from_slice(id.as_bytes());
        }

        let mut graph = Graph::from_lists(&[]);
        let mut dropped = 0u32;
        let mut rows: Vec<u32> = Vec::new();
        for row in 0..n {
            rows.clear();
            let ps = &self.parent_ids
                [self.parent_start[row] as usize..self.parent_start[row + 1] as usize];
            for p in ps {
                match self.index.get(p) {
                    Some(&pr) if pr as usize > row => rows.push(pr),
                    _ => dropped += 1,
                }
            }
            graph.push_row(&rows);
        }

        let mut author_start = vec![0u32];
        let mut author_text = String::new();
        for (name, email) in &self.author_list {
            author_text.push_str(name);
            author_start.push(author_text.len() as u32);
            author_text.push_str(email);
            author_start.push(author_text.len() as u32);
        }

        let mut chip_row = Vec::new();
        let mut chip_kind = Vec::new();
        let mut chip_flags = Vec::new();
        let mut chip_name_start = vec![0u32];
        let mut chip_names = String::new();
        let mut i = 0;
        while i < self.refs.len() {
            let row = self.refs[i].0;
            let mut j = i;
            while j < self.refs.len() && self.refs[j].0 == row {
                j += 1;
            }
            for (kind, flags, name) in chips_for_row(self.refs[i..j].iter().map(|(_, r)| r)) {
                chip_row.push(row);
                chip_kind.push(kind as u8);
                chip_flags.push(flags);
                chip_names.push_str(&name);
                chip_name_start.push(chip_names.len() as u32);
            }
            i = j;
        }

        let layout_start = std::time::Instant::now();
        let layout = Layout::compute(&graph, interval);
        let layout_time = layout_start.elapsed();
        let reference_time = self.time.iter().copied().max().unwrap_or(0);
        let mut subject_start = self.subject_start;
        if subject_start.is_empty() {
            subject_start.push(0);
        }
        let mut snap = Snapshot {
            hash_len,
            ids,
            graph,
            author_of: self.author_of,
            time: self.time,
            tz: self.tz,
            subject_start,
            subjects: self.subjects,
            author_start,
            author_text,
            chip_row,
            chip_kind,
            chip_flags,
            chip_name_start,
            chip_names,
            layout,
            reference_time,
            dropped_parents: dropped,
            initials_start: Vec::new(),
            initials: String::new(),
            avatar: Vec::new(),
        };
        snap.derive();
        snap.shrink();
        (snap, layout_time)
    }
}

/// Turns the refs of one commit into ordered chips `(kind, flags, name)`.
fn chips_for_row<'a>(
    refs: impl Iterator<Item = &'a crate::history::RefName>,
) -> Vec<(ChipKind, u8, String)> {
    let mut head = false;
    let mut locals: Vec<(String, u8)> = Vec::new();
    let mut remotes: Vec<String> = Vec::new();
    let mut tags: Vec<String> = Vec::new();
    for r in refs {
        match r.kind {
            RefKind::DetachedHead => head = true,
            RefKind::LocalBranch => {
                locals.push((r.name.clone(), if r.is_head { FLAG_HEAD } else { 0 }))
            }
            RefKind::RemoteBranch => remotes.push(r.name.clone()),
            RefKind::Tag => tags.push(r.name.clone()),
        }
    }
    remotes.retain(|remote| {
        let short = remote.split_once('/').map(|(_, b)| b).unwrap_or(remote);
        match locals.iter_mut().find(|(name, _)| name == short) {
            Some(local) => {
                local.1 |= FLAG_ON_REMOTE;
                false
            }
            None => true,
        }
    });
    locals.sort_by(|a, b| {
        (b.1 & FLAG_HEAD)
            .cmp(&(a.1 & FLAG_HEAD))
            .then_with(|| a.0.cmp(&b.0))
    });
    locals.dedup_by(|a, b| a.0 == b.0);
    remotes.sort();
    remotes.dedup();
    tags.sort();
    tags.dedup();
    let mut out = Vec::new();
    if head {
        out.push((ChipKind::Head, 0, "HEAD".to_string()));
    }
    out.extend(locals.into_iter().map(|(n, f)| (ChipKind::Branch, f, n)));
    out.extend(remotes.into_iter().map(|n| (ChipKind::Remote, 0, n)));
    out.extend(tags.into_iter().map(|n| (ChipKind::Tag, 0, n)));
    out
}

/// Avatar initials: first letters of the first and last words, upper-cased; one letter for a
/// single word; `?` for an empty name.
fn initials_of(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let mut out = String::new();
    let mut push_first = |w: &str| {
        if let Some(c) = w.chars().next() {
            out.extend(c.to_uppercase());
        }
    };
    match words.len() {
        0 => return "?".to_string(),
        1 => push_first(words[0]),
        _ => {
            push_first(words[0]);
            push_first(words[words.len() - 1]);
        }
    }
    out
}

/// Avatar colour from the email: FNV-1a over the ASCII-lowercased bytes, modulo the palette.
fn avatar_of(email: &str) -> u8 {
    let mut h: u32 = 0x811C_9DC5;
    for b in email.bytes() {
        h ^= b.to_ascii_lowercase() as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    (h % AVATAR_COLORS as u32) as u8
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
        self.chip_range(row).map(move |i| self.chip(i))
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
            name: &self.chip_names
                [self.chip_name_start[i] as usize..self.chip_name_start[i + 1] as usize],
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
        self.subjects.capacity()
            + self.author_text.capacity()
            + self.chip_names.capacity()
            + self.initials.capacity()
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
        let n = self.row_count() as usize;
        let (cp_start, cp_slots) = self.layout.checkpoint_parts();
        let mut out = Vec::with_capacity(HEADER_LEN + self.heap_bytes());
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&[self.hash_len, 0, 0, 0]);
        for v in [
            n as u32,
            self.graph.parent_rows().len() as u32,
            self.author_count(),
            self.chip_row.len() as u32,
            self.subjects.len() as u32,
            self.author_text.len() as u32,
            self.chip_names.len() as u32,
            self.layout.interval(),
            cp_slots.len() as u32,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.layout.width().to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&self.layout.width_sum().to_le_bytes());
        out.extend_from_slice(&self.reference_time.to_le_bytes());
        out.extend_from_slice(&self.dropped_parents.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        debug_assert_eq!(out.len(), HEADER_LEN);

        out.extend_from_slice(&self.ids);
        put_u32s(&mut out, self.graph.offsets());
        put_u32s(&mut out, self.graph.parent_rows());
        put_u32s(&mut out, &self.author_of);
        for v in &self.time {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in &self.tz {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in self.layout.lanes() {
            out.extend_from_slice(&v.to_le_bytes());
        }
        put_u32s(&mut out, &self.subject_start);
        out.extend_from_slice(self.subjects.as_bytes());
        put_u32s(&mut out, &self.author_start);
        out.extend_from_slice(self.author_text.as_bytes());
        put_u32s(&mut out, &self.chip_row);
        out.extend_from_slice(&self.chip_kind);
        out.extend_from_slice(&self.chip_flags);
        put_u32s(&mut out, &self.chip_name_start);
        out.extend_from_slice(self.chip_names.as_bytes());
        put_u32s(&mut out, cp_start);
        put_u32s(&mut out, cp_slots);
        out
    }

    /// Writes the snapshot to `path`.
    pub fn save(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        std::fs::write(path, self.to_bytes())
    }

    /// Parses and fully validates a snapshot from bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Snapshot, SnapshotError> {
        use SnapshotError::Corrupt;
        let m = bytes.len().min(8);
        if bytes[..m] != MAGIC[..m] {
            return Err(SnapshotError::BadMagic);
        }
        if bytes.len() < 12 {
            return Err(SnapshotError::Truncated);
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if version != FORMAT_VERSION {
            return Err(SnapshotError::UnsupportedVersion(version));
        }
        if bytes.len() < HEADER_LEN {
            return Err(SnapshotError::Truncated);
        }
        let h = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as u64;
        let hash_len = bytes[12];
        if hash_len != 20 && hash_len != 32 {
            return Err(Corrupt("object id length"));
        }
        let (n, np, na, nc, ns, nat, ncn, interval, ncs) = (
            h(16),
            h(20),
            h(24),
            h(28),
            h(32),
            h(36),
            h(40),
            h(44),
            h(48),
        );
        if interval == 0 {
            return Err(Corrupt("checkpoint interval"));
        }
        let width = u16::from_le_bytes(bytes[52..54].try_into().unwrap());
        let width_sum = u64::from_le_bytes(bytes[56..64].try_into().unwrap());
        let reference_time = i64::from_le_bytes(bytes[64..72].try_into().unwrap());
        let dropped_parents = h(72) as u32;
        let ncp = n.div_ceil(interval) + 1;
        let expected = HEADER_LEN as u64
            + n * hash_len as u64
            + (n + 1) * 4
            + np * 4
            + n * (4 + 8 + 2 + 2)
            + (n + 1) * 4
            + ns
            + (2 * na + 1) * 4
            + nat
            + nc * (4 + 1 + 1)
            + (nc + 1) * 4
            + ncn
            + ncp * 4
            + ncs * 4;
        if (bytes.len() as u64) < expected {
            return Err(SnapshotError::Truncated);
        }
        if (bytes.len() as u64) > expected {
            return Err(SnapshotError::TrailingBytes);
        }
        let (n, np, na, nc, ns, nat, ncn, ncs) = (
            n as usize,
            np as usize,
            na as usize,
            nc as usize,
            ns as usize,
            nat as usize,
            ncn as usize,
            ncs as usize,
        );

        let mut r = Reader {
            bytes,
            pos: HEADER_LEN,
        };
        let ids = r.take(n * hash_len as usize).to_vec();
        let parent_start = r.u32s(n + 1);
        let parents = r.u32s(np);
        let author_of = r.u32s(n);
        let time: Vec<i64> = r
            .take(n * 8)
            .chunks_exact(8)
            .map(|c| i64::from_le_bytes(c.try_into().unwrap()))
            .collect();
        let tz: Vec<i16> = r
            .take(n * 2)
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes(c.try_into().unwrap()))
            .collect();
        let lanes: Vec<u16> = r
            .take(n * 2)
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes(c.try_into().unwrap()))
            .collect();
        let subject_start = r.u32s(n + 1);
        let subjects = r.text(ns).ok_or(Corrupt("subject text is not UTF-8"))?;
        let author_start = r.u32s(2 * na + 1);
        let author_text = r.text(nat).ok_or(Corrupt("author text is not UTF-8"))?;
        let chip_row = r.u32s(nc);
        let chip_kind = r.take(nc).to_vec();
        let chip_flags = r.take(nc).to_vec();
        let chip_name_start = r.u32s(nc + 1);
        let chip_names = r.text(ncn).ok_or(Corrupt("chip names are not UTF-8"))?;
        let cp_start = r.u32s(ncp as usize);
        let cp_slots = r.u32s(ncs);
        debug_assert_eq!(r.pos, bytes.len());

        let graph =
            Graph::from_parts(parent_start, parents).map_err(|_| Corrupt("parent links"))?;
        if graph.len() != n {
            return Err(Corrupt("parent offsets"));
        }
        if author_of.iter().any(|&a| a as usize >= na) {
            return Err(Corrupt("author index out of range"));
        }
        check_offsets(&subject_start, &subjects).ok_or(Corrupt("subject offsets"))?;
        check_offsets(&author_start, &author_text).ok_or(Corrupt("author offsets"))?;
        check_offsets(&chip_name_start, &chip_names).ok_or(Corrupt("chip name offsets"))?;
        if chip_row.windows(2).any(|w| w[0] > w[1]) || chip_row.iter().any(|&c| c as usize >= n) {
            return Err(Corrupt("chip rows"));
        }
        if chip_kind.iter().any(|&k| ChipKind::from_u8(k).is_none()) {
            return Err(Corrupt("chip kind"));
        }
        if lanes.iter().any(|&l| l >= width) {
            return Err(Corrupt("lane outside the stored width"));
        }
        let layout =
            Layout::from_parts(lanes, interval as u32, cp_start, cp_slots, width, width_sum)
                .ok_or(Corrupt("layout checkpoints"))?;

        let mut snap = Snapshot {
            hash_len,
            ids,
            graph,
            author_of,
            time,
            tz,
            subject_start,
            subjects,
            author_start,
            author_text,
            chip_row,
            chip_kind,
            chip_flags,
            chip_name_start,
            chip_names,
            layout,
            reference_time,
            dropped_parents,
            initials_start: Vec::new(),
            initials: String::new(),
            avatar: Vec::new(),
        };
        snap.derive();
        Ok(snap)
    }

    /// Computes the fields that are derived rather than stored (initials, avatar colours).
    fn derive(&mut self) {
        let na = self.author_count();
        self.initials_start = Vec::with_capacity(na as usize + 1);
        self.initials_start.push(0);
        self.initials.clear();
        self.avatar = Vec::with_capacity(na as usize);
        for a in 0..na {
            let initials = initials_of(self.author_name(a));
            let avatar = avatar_of(self.author_email(a));
            self.initials.push_str(&initials);
            self.initials_start.push(self.initials.len() as u32);
            self.avatar.push(avatar);
        }
    }

    fn shrink(&mut self) {
        self.ids.shrink_to_fit();
        self.author_of.shrink_to_fit();
        self.time.shrink_to_fit();
        self.tz.shrink_to_fit();
        self.subject_start.shrink_to_fit();
        self.subjects.shrink_to_fit();
        self.author_start.shrink_to_fit();
        self.author_text.shrink_to_fit();
        self.chip_row.shrink_to_fit();
        self.chip_kind.shrink_to_fit();
        self.chip_flags.shrink_to_fit();
        self.chip_name_start.shrink_to_fit();
        self.chip_names.shrink_to_fit();
        self.initials.shrink_to_fit();
    }

    /// Moves the snapshot to the heap for the rest of the process and returns a `'static`
    /// reference. A probe keeps one snapshot for its whole life; with a `&'static Snapshot` it can
    /// keep a reusable [`Rows`](crate::rows::Rows) in the same struct and refill it every frame.
    /// This is the pattern both probes should use.
    ///
    /// ```
    /// use probe_core::rows::{RowOptions, Rows};
    /// use probe_core::snapshot::Snapshot;
    ///
    /// struct GraphView {
    ///     snap: &'static Snapshot,
    ///     rows: Rows<'static>,
    /// }
    ///
    /// // In a probe: Snapshot::load("probe-100k-topo.snap")?.into_static()
    /// let snap = Snapshot::from_records([]).into_static();
    /// let mut view = GraphView { snap, rows: Rows::new(snap) };
    /// // Every frame:
    /// view.rows.fill(0..60, &RowOptions::default());
    /// assert!(view.rows.is_empty() && view.snap.row_count() == 0);
    /// ```
    pub fn into_static(self) -> &'static Snapshot {
        Box::leak(Box::new(self))
    }

    /// Loads a snapshot file with one read, then decodes and validates it.
    pub fn load(path: impl AsRef<Path>) -> Result<Snapshot, SnapshotError> {
        let bytes = std::fs::read(path)?;
        Snapshot::from_bytes(&bytes)
    }
}

fn put_u32s(out: &mut Vec<u8>, values: &[u32]) {
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Offsets must start at 0, never decrease, end at the text length and fall on char boundaries.
fn check_offsets(offsets: &[u32], text: &str) -> Option<()> {
    if offsets.first() != Some(&0) || *offsets.last()? as usize != text.len() {
        return None;
    }
    if offsets.windows(2).any(|w| w[0] > w[1])
        || offsets.iter().any(|&o| !text.is_char_boundary(o as usize))
    {
        return None;
    }
    Some(())
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> &'a [u8] {
        let s = &self.bytes[self.pos..self.pos + len];
        self.pos += len;
        s
    }

    fn u32s(&mut self, count: usize) -> Vec<u32> {
        self.take(count * 4)
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect()
    }

    fn text(&mut self, len: usize) -> Option<String> {
        std::str::from_utf8(self.take(len)).ok().map(str::to_string)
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
        let mut r0 = rec(
            0,
            &[1, 2],
            "Ada Lovelace",
            "Merge branch 'feature' into main",
        );
        r0.refs = vec![
            RefName {
                kind: RefKind::LocalBranch,
                name: "main".into(),
                is_head: true,
            },
            RefName::new(RefKind::RemoteBranch, "origin/main"),
            RefName::new(RefKind::Tag, "v2.0"),
        ];
        let r1 = rec(
            1,
            &[3],
            "Grace Hopper",
            "Fix the parser \u{fffd} for caf\u{e9} input",
        );
        let mut r2 = rec(2, &[3], "Ada Lovelace", "Add feature");
        r2.refs = vec![RefName::new(RefKind::LocalBranch, "feature")];
        let mut r3 = rec(3, &[], "Zoë Ångström-Øberg", "Initial commit");
        r3.refs = vec![
            RefName::new(RefKind::Tag, "v1.0"),
            RefName::new(RefKind::DetachedHead, "HEAD"),
        ];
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
            RefName {
                kind: RefKind::LocalBranch,
                name: "main".into(),
                is_head: true,
            },
            RefName::new(RefKind::LocalBranch, "feature"),
            RefName::new(RefKind::RemoteBranch, "upstream/main"),
            RefName::new(RefKind::RemoteBranch, "origin/feature-x"),
            RefName::new(RefKind::Tag, "v0"),
        ];
        let s = Snapshot::from_records([r]);
        let chips: Vec<_> = s
            .chips(0)
            .map(|c| (c.kind, c.name.to_string(), c.is_head, c.on_remote))
            .collect();
        assert_eq!(
            chips,
            vec![
                (ChipKind::Branch, "main".to_string(), true, true),
                (ChipKind::Branch, "feature".to_string(), false, false),
                (ChipKind::Branch, "zeta".to_string(), false, false),
                (
                    ChipKind::Remote,
                    "origin/feature-x".to_string(),
                    false,
                    false
                ),
                (ChipKind::Tag, "v0".to_string(), false, false),
                (ChipKind::Tag, "v1".to_string(), false, false),
            ]
        );
        let s = sample();
        let chips: Vec<_> = s.chips(3).map(|c| (c.kind, c.name)).collect();
        assert_eq!(
            chips,
            vec![(ChipKind::Head, "HEAD"), (ChipKind::Tag, "v1.0")]
        );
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
        assert!(matches!(
            Snapshot::from_bytes(&bad),
            Err(SnapshotError::BadMagic)
        ));
        for v in [0u32, 2, 99] {
            let mut old = bytes.clone();
            old[8..12].copy_from_slice(&v.to_le_bytes());
            assert!(
                matches!(Snapshot::from_bytes(&old), Err(SnapshotError::UnsupportedVersion(x)) if x == v)
            );
        }
        assert!(matches!(
            Snapshot::from_bytes(&bytes[..10]),
            Err(SnapshotError::Truncated)
        ));
        for cut in [HEADER_LEN, HEADER_LEN + 7, bytes.len() - 1] {
            assert!(
                matches!(
                    Snapshot::from_bytes(&bytes[..cut]),
                    Err(SnapshotError::Truncated)
                ),
                "cut {cut}"
            );
        }
        let mut long = bytes.clone();
        long.push(0);
        assert!(matches!(
            Snapshot::from_bytes(&long),
            Err(SnapshotError::TrailingBytes)
        ));
        let mut hl = bytes.clone();
        hl[12] = 21;
        assert!(matches!(
            Snapshot::from_bytes(&hl),
            Err(SnapshotError::Corrupt(_))
        ));
    }

    #[test]
    fn load_rejects_corrupt_sections() {
        // A parent above its child.
        let mut s = sample();
        s.graph = Graph::from_lists(&[vec![1, 2], vec![0], vec![3], vec![]]);
        assert!(matches!(
            Snapshot::from_bytes(&s.to_bytes()),
            Err(SnapshotError::Corrupt(_))
        ));
        // Invalid UTF-8 in the subject arena.
        let s = sample();
        let mut bytes = s.to_bytes();
        let at = find(&bytes, b"Initial commit");
        bytes[at] = 0xFF;
        assert!(matches!(
            Snapshot::from_bytes(&bytes),
            Err(SnapshotError::Corrupt(_))
        ));
        // Author index out of range.
        let mut s = sample();
        s.author_of[1] = 99;
        assert!(matches!(
            Snapshot::from_bytes(&s.to_bytes()),
            Err(SnapshotError::Corrupt(_))
        ));
        // Chip on a row that does not exist.
        let mut s = sample();
        *s.chip_row.last_mut().unwrap() = 50;
        assert!(matches!(
            Snapshot::from_bytes(&s.to_bytes()),
            Err(SnapshotError::Corrupt(_))
        ));
        // Lane outside the stored width.
        let mut s = sample();
        let (st, sl) = s.layout.checkpoint_parts();
        let (st, sl) = (st.to_vec(), sl.to_vec());
        let mut lanes = s.layout.lanes().to_vec();
        lanes[2] = 40;
        s.layout =
            Layout::from_parts(lanes, s.layout.interval(), st, sl, s.layout.width(), 8).unwrap();
        assert!(matches!(
            Snapshot::from_bytes(&s.to_bytes()),
            Err(SnapshotError::Corrupt(_))
        ));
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
            rec(
                i,
                &ps,
                ["A B", "C D", "E F"][i as usize % 3],
                "Some subject line of typical length here",
            )
        });
        let s = Snapshot::from_records(records);
        let per_commit = s.heap_bytes_without_text() as f64 / n as f64;
        assert!(per_commit < 60.0, "{per_commit} bytes per commit");
    }
}
