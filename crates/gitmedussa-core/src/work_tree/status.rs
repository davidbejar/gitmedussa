//! The status of the work tree: one `git status --porcelain=v2 -z` run, parsed as it arrives.

use std::io::Read;

use crate::error::{Error, Result};
use crate::git::{ConversionConfig, Repository, WorkTreeSubcommand};
use crate::oid::ObjectId;

use super::attrs::check_attrs;
use super::disk::{look, OnDisk};
use super::operation::{operation_in, Operation};

/// How one entry of a status list changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusChange {
    /// New in the index (staged), or added with `git add -N` (unstaged).
    Added,
    /// The content or the mode changed.
    Modified,
    /// Gone from the index (staged) or from the disk (unstaged).
    Deleted,
    /// Moved, with or without edits ([`StatusEntry::old_path`], [`StatusEntry::similarity`]).
    Renamed,
    /// Copied from another path (only when the config asks Git to find copies).
    Copied,
    /// The kind of entry changed: a file became a symlink or a submodule, or the other way round.
    TypeChanged,
    /// Not merged yet: see [`StatusEntry::conflict`].
    Conflicted,
}

/// Which sides of a merge touched a conflicted path, as `git status` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// `DD`: both deleted.
    BothDeleted,
    /// `AU`: added by us.
    AddedByUs,
    /// `UD`: deleted by them.
    DeletedByThem,
    /// `UA`: added by them.
    AddedByThem,
    /// `DU`: deleted by us.
    DeletedByUs,
    /// `AA`: both added.
    BothAdded,
    /// `UU`: both modified.
    BothModified,
}

/// The counts the work-in-progress row shows. Exact, whatever the lists are cut to on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusCounts {
    /// Entries in the staged list.
    pub staged: usize,
    /// Entries in the unstaged list, conflicted ones included.
    pub unstaged: usize,
    /// Entries in the untracked list; an untracked folder counts as one.
    pub untracked: usize,
    /// Conflicted entries (all of them are in the unstaged list too).
    pub conflicted: usize,
}

/// One entry, kept compact: its paths live in the status's shared buffer.
#[derive(Clone, Debug)]
struct Record {
    path: (u32, u32),
    old_path: Option<(u32, u32)>,
    change: StatusChange,
    conflict: Option<Conflict>,
    old_mode: u32,
    new_mode: u32,
    old_id: Option<ObjectId>,
    new_id: Option<ObjectId>,
    similarity: u8,
    submodule: bool,
}

/// The uncommitted state of a work tree. Made by [`read_status`].
///
/// - **Staged**: the index against `HEAD` (everything is "added" before the first commit).
/// - **Unstaged**: the files on disk against the index, conflicted paths included.
/// - **Untracked**: files Git does not track and does not ignore. A folder holding only
///   untracked files is one entry ([`UntrackedEntry::is_folder`]), as plain `git status`
///   shows it; [`untracked_files`](crate::untracked_files) lists its files. Ignored files never
///   appear.
///
/// A path changed in the index and again on disk is in both lists. Paths are bytes, relative to
/// the top of the work tree, `/`-separated, not necessarily UTF-8, in Git's order.
#[derive(Clone, Debug, Default)]
pub struct WorkTreeStatus {
    paths: Vec<u8>,
    staged: Vec<Record>,
    unstaged: Vec<Record>,
    untracked: Vec<((u32, u32), bool)>,
    operation: Option<Operation>,
    head: Option<ObjectId>,
    filtered_unknown: usize,
}

impl WorkTreeStatus {
    /// The staged entries.
    pub fn staged(&self) -> impl ExactSizeIterator<Item = StatusEntry<'_>> + '_ {
        self.staged.iter().map(|record| StatusEntry {
            paths: &self.paths,
            record,
        })
    }

    /// The unstaged entries, conflicted ones included.
    pub fn unstaged(&self) -> impl ExactSizeIterator<Item = StatusEntry<'_>> + '_ {
        self.unstaged.iter().map(|record| StatusEntry {
            paths: &self.paths,
            record,
        })
    }

    /// The untracked entries.
    pub fn untracked(&self) -> impl ExactSizeIterator<Item = UntrackedEntry<'_>> + '_ {
        self.untracked
            .iter()
            .map(|&((start, len), is_folder)| UntrackedEntry {
                path: slice(&self.paths, (start, len)),
                is_folder,
            })
    }

    /// The exact counts per list.
    pub fn counts(&self) -> StatusCounts {
        StatusCounts {
            staged: self.staged.len(),
            unstaged: self.unstaged.len(),
            untracked: self.untracked.len(),
            conflicted: self
                .unstaged
                .iter()
                .filter(|r| r.conflict.is_some())
                .count(),
        }
    }

    /// True when all three lists are empty: no work-in-progress row.
    pub fn is_clean(&self) -> bool {
        self.staged.is_empty() && self.unstaged.is_empty() && self.untracked.is_empty()
    }

    /// The merge, rebase, cherry-pick or revert in progress, if any.
    pub fn operation(&self) -> Option<Operation> {
        self.operation
    }

    /// The commit `HEAD` pointed at when the status was read; `None` before the first commit.
    pub fn head(&self) -> Option<ObjectId> {
        self.head
    }

    /// How many files Git listed as modified on disk that are left out of the unstaged list,
    /// because only their filter could tell whether they changed. Exactly the unstaged
    /// modifications (same mode, a regular file, not a conflict) whose `filter` attribute names
    /// a driver with a clean or process command, and whose size the index recorded equals their
    /// size on disk, or is 0 (except the empty blob with a non-empty file, which is listed).
    ///
    /// Git lists such a file whenever it cannot trust its stat data: its time changed (a touch,
    /// a checkout, a copy), or it is "racily clean", written in the same second as the index
    /// (or later), which is common just after `git add`, a commit or a checkout. A file whose
    /// content did change but kept its size is counted too: without the filter it cannot be
    /// told apart. 0 when no configured driver has a clean or process command.
    pub fn filtered_unknown(&self) -> usize {
        self.filtered_unknown
    }

    /// The bytes of heap memory this value holds.
    pub fn retained_bytes(&self) -> usize {
        self.paths.capacity()
            + (self.staged.capacity() + self.unstaged.capacity()) * std::mem::size_of::<Record>()
            + self.untracked.capacity() * std::mem::size_of::<((u32, u32), bool)>()
    }
}

fn slice(paths: &[u8], (start, len): (u32, u32)) -> &[u8] {
    &paths[start as usize..(start + len) as usize]
}

/// One staged or unstaged entry, borrowed from its [`WorkTreeStatus`].
#[derive(Clone, Copy, Debug)]
pub struct StatusEntry<'a> {
    paths: &'a [u8],
    record: &'a Record,
}

impl<'a> StatusEntry<'a> {
    /// The path (for a rename, the new one).
    pub fn path(&self) -> &'a [u8] {
        slice(self.paths, self.record.path)
    }

    /// For a rename or copy, the path it came from.
    pub fn old_path(&self) -> Option<&'a [u8]> {
        self.record.old_path.map(|p| slice(self.paths, p))
    }

    /// How it changed.
    pub fn change(&self) -> StatusChange {
        self.record.change
    }

    /// For a conflicted path, which sides touched it.
    pub fn conflict(&self) -> Option<Conflict> {
        self.record.conflict
    }

    /// For a rename or copy, how similar the two files are, in percent.
    pub fn similarity(&self) -> Option<u8> {
        self.record.old_path.map(|_| self.record.similarity)
    }

    /// The mode on the old side (`HEAD` for a staged entry; the index, or for a conflict "ours",
    /// for an unstaged one); 0 when there is none.
    pub fn old_mode(&self) -> u32 {
        self.record.old_mode
    }

    /// The mode on the new side (the index for a staged entry, the file on disk for an unstaged
    /// one); 0 when there is none.
    pub fn new_mode(&self) -> u32 {
        self.record.new_mode
    }

    /// The blob on the old side; `None` when there is no old side. For a submodule, a commit of
    /// the submodule.
    pub fn old_blob(&self) -> Option<ObjectId> {
        self.record.old_id
    }

    /// The blob on the new side of a staged entry; always `None` for an unstaged one, whose new
    /// side is the file on disk.
    pub fn new_blob(&self) -> Option<ObjectId> {
        self.record.new_id
    }

    /// True for a submodule. Only a change of its commit is reported, never changes inside it.
    pub fn is_submodule(&self) -> bool {
        self.record.submodule
    }
}

/// One untracked entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UntrackedEntry<'a> {
    /// The path, without a trailing `/` for a folder.
    pub path: &'a [u8],
    /// A folder whose files are all untracked: one entry for all of them.
    pub is_folder: bool,
}

/// Reads the uncommitted state of `repo`'s work tree.
///
/// `None` when there is no work tree to read: a bare repository, a folder inside `.git` was
/// opened, or the work tree the config names (`core.worktree`) is not the opened folder or a
/// folder above it (see [`Repository::readable_work_tree`]).
///
/// # The runs
///
/// ```text
/// git config -z --includes --get-regexp ^(filter\..+|core\.autocrlf)$
/// git --literal-pathspecs status --ignore-submodules=dirty --porcelain=v2 -z --branch
///     --no-ahead-behind --untracked-files=normal --ignored=no --find-renames
///     (with every filter driver switched off, see Repository::work_tree_command)
/// ```
///
/// When the config defines a filter that converts files on the way in, and a file is listed as
/// modified on disk with the same mode, two more short runs find whether only its filter could
/// tell: `git check-attr -z --stdin filter` for those paths and
/// `git --literal-pathspecs ls-files --debug -z -- <paths>` for the size the index recorded.
/// Git decides from the size without reading the file when it differs (and the recorded size is
/// not 0); otherwise it has to compare content, which without the filter is meaningless. Such a
/// file is left out and counted in [`WorkTreeStatus::filtered_unknown`].
///
/// The operation in progress comes from the state files in the git dir.
///
/// Reads `git` as it writes, in 64 KiB blocks: the output is never held whole. Blocks the
/// calling thread until `git status` is done; call it off the UI thread.
pub fn read_status(repo: &Repository) -> Result<Option<WorkTreeStatus>> {
    let Some(top) = repo.readable_work_tree() else {
        return Ok(None);
    };
    let config = ConversionConfig::read(repo)?;
    let mut stream = repo
        .work_tree_command_with(WorkTreeSubcommand::Status, &config)?
        .args(STATUS_ARGS)
        .stream()?;
    let label = stream.label().to_string();
    let mut parser = StatusParser::default();
    let mut block = vec![0u8; READ_BLOCK];
    loop {
        match stream.read(&mut block) {
            Ok(0) => break,
            Ok(n) => parser.feed(&block[..n])?,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(Error::git_io(label, &e)),
        }
    }
    stream.finish()?;
    let mut status = parser.finish()?;
    status.operation = operation_in(repo.git_dir());
    leave_out_what_only_a_filter_could_tell(repo, top, &config, &mut status)?;
    Ok(Some(status))
}

/// The status options after the builder's own.
const STATUS_ARGS: &[&str] = &[
    "--porcelain=v2",
    "-z",
    "--branch",
    "--no-ahead-behind",
    "--untracked-files=normal",
    "--ignored=no",
    "--find-renames",
];

/// Size of one read from `git`.
const READ_BLOCK: usize = 64 * 1024;

/// The most path bytes given to one `ls-files` run: Windows limits a command line to 32,767
/// characters.
const MAX_PATH_ARGS_BYTES: usize = 16 * 1024;

/// Removes from the unstaged list the files that use a converting filter and whose stat data
/// leaves Git only the content to compare (see [`read_status`]).
fn leave_out_what_only_a_filter_could_tell(
    repo: &Repository,
    top: &std::path::Path,
    config: &ConversionConfig,
    status: &mut WorkTreeStatus,
) -> Result<()> {
    if !config.drivers.iter().any(|d| d.converts_on_the_way_in()) {
        return Ok(());
    }
    let candidates: Vec<usize> = status
        .unstaged
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r.change == StatusChange::Modified
                && !r.submodule
                && r.conflict.is_none()
                && r.old_mode == r.new_mode
                && matches!(r.old_mode, 0o100644 | 0o100755)
        })
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return Ok(());
    }
    let paths: Vec<&[u8]> = candidates
        .iter()
        .map(|&i| slice(&status.paths, status.unstaged[i].path))
        .collect();
    let attrs = check_attrs(repo, &["filter"], &paths)?;
    let filtered: Vec<usize> = candidates
        .iter()
        .zip(&attrs)
        .filter(|(_, values)| {
            values[0]
                .value()
                .and_then(|name| config.driver(name))
                .is_some_and(|d| d.converts_on_the_way_in())
        })
        .map(|(&i, _)| i)
        .collect();
    if filtered.is_empty() {
        return Ok(());
    }
    let filtered_paths: Vec<&[u8]> = filtered
        .iter()
        .map(|&i| slice(&status.paths, status.unstaged[i].path))
        .collect();
    let recorded = index_sizes(repo, config, &filtered_paths)?;
    let mut drop = vec![false; status.unstaged.len()];
    for (&i, path) in filtered.iter().zip(&filtered_paths) {
        let Some(&recorded) = recorded.get(*path) else {
            continue;
        };
        let on_disk = match look(top, path) {
            Ok(OnDisk::File(_, meta)) => meta.len(),
            _ => continue,
        };
        if only_a_filter_could_tell(recorded, on_disk, status.unstaged[i].old_id) {
            drop[i] = true;
        }
    }
    let before = status.unstaged.len();
    let mut index = 0;
    status.unstaged.retain(|_| {
        let keep = !drop[index];
        index += 1;
        keep
    });
    status.filtered_unknown = before - status.unstaged.len();
    Ok(())
}

/// Whether Git, for a modified-looking file with a converting filter, has to compare content
/// through the filter: the index's recorded size (`recorded`) equals the size on disk in its low
/// 32 bits (`ce_match_stat_basic` in `read-cache.c`), or it is 0 (a "racily clean" entry, or
/// one written without stat data, which `ie_modified` always compares). One exception is
/// certain: a recorded size of 0 for the empty blob, with a file on disk that is not empty, is
/// a change (no real clean filter turns content into nothing).
fn only_a_filter_could_tell(recorded: u32, on_disk: u64, index_blob: Option<ObjectId>) -> bool {
    if recorded == 0 {
        return !(index_blob == Some(EMPTY_BLOB) && on_disk > 0);
    }
    recorded == on_disk as u32
}

/// The id of the empty blob.
const EMPTY_BLOB: ObjectId = ObjectId::from_bytes([
    0xe6, 0x9d, 0xe2, 0x9b, 0xb2, 0xd1, 0xd6, 0x43, 0x4b, 0x8b, 0x29, 0xae, 0x77, 0x5a, 0xd8, 0xc2,
    0xe4, 0x8c, 0x53, 0x91,
]);

/// The file sizes the index recorded for `paths`, from `ls-files --debug` (which reads the index
/// and hashes nothing), in runs of at most [`MAX_PATH_ARGS_BYTES`] of paths.
fn index_sizes(
    repo: &Repository,
    config: &ConversionConfig,
    paths: &[&[u8]],
) -> Result<std::collections::HashMap<Vec<u8>, u32>> {
    let mut sizes = std::collections::HashMap::with_capacity(paths.len());
    let mut start = 0;
    while start < paths.len() {
        let mut end = start;
        let mut bytes = 0;
        while end < paths.len() && (end == start || bytes + paths[end].len() <= MAX_PATH_ARGS_BYTES)
        {
            bytes += paths[end].len() + 1;
            end += 1;
        }
        let mut cmd = repo
            .work_tree_command_with(WorkTreeSubcommand::LsFiles, config)?
            .args(["--debug", "-z", "--"]);
        for path in &paths[start..end] {
            cmd = cmd.arg(path_arg(path)?);
        }
        let out = cmd.run()?;
        parse_debug_sizes(&out, &mut sizes)?;
        start = end;
    }
    Ok(sizes)
}

/// A path as a command-line argument.
pub(super) fn path_arg(path: &[u8]) -> Result<std::ffi::OsString> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(std::ffi::OsStr::from_bytes(path).to_os_string())
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(path)
            .map(std::ffi::OsString::from)
            .map_err(|_| bad("a path that is not UTF-8"))
    }
}

/// Parses `ls-files --debug -z`: each path ends in NUL and is followed by five lines (`ctime`,
/// `mtime`, `dev`/`ino`, `uid`/`gid`, `size`/`flags`), each ending in a line feed (`print_debug`
/// in `builtin/ls-files.c`, v2.31.0).
fn parse_debug_sizes(
    out: &[u8],
    sizes: &mut std::collections::HashMap<Vec<u8>, u32>,
) -> Result<()> {
    let bad = |detail: &str| Error::malformed_output("git ls-files --debug", detail);
    let mut rest = out;
    while !rest.is_empty() {
        let end = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| bad("a path without its end"))?;
        let path = &rest[..end];
        rest = &rest[end + 1..];
        let mut size = None;
        for _ in 0..5 {
            let line_end = rest
                .iter()
                .position(|&b| b == b'\n')
                .ok_or_else(|| bad("a cut-short entry"))?;
            let line = &rest[..line_end];
            rest = &rest[line_end + 1..];
            if let Some(value) = line.trim_ascii_start().strip_prefix(b"size: ") {
                let digits = value.split(|&b| b == b'\t').next().unwrap_or_default();
                size = std::str::from_utf8(digits)
                    .ok()
                    .and_then(|d| d.parse().ok());
            }
        }
        let size = size.ok_or_else(|| bad("an entry without its size"))?;
        sizes.insert(path.to_vec(), size);
    }
    Ok(())
}

/// The words for errors of the status run.
const COMMAND: &str = "git status";

/// Longest single field (a record with its path) accepted: a guard against an endless field.
const MAX_FIELD: usize = 1 << 20;

/// Parses `git status --porcelain=v2 -z --branch` output fed in pieces of any size. Every record
/// ends in NUL; a rename or copy record is followed by one more field, the path it came from.
#[derive(Debug, Default)]
pub(crate) struct StatusParser {
    status: WorkTreeStatus,
    /// The field read so far, not yet ended by a NUL.
    field: Vec<u8>,
    /// A rename or copy record waiting for its source path: which list holds it, and where.
    waiting_for_source: Option<(bool, usize)>,
}

impl StatusParser {
    pub(crate) fn feed(&mut self, mut chunk: &[u8]) -> Result<()> {
        while let Some(end) = chunk.iter().position(|&b| b == 0) {
            if self.field.is_empty() {
                self.field_done(&chunk[..end])?;
            } else {
                let mut field = std::mem::take(&mut self.field);
                field.extend_from_slice(&chunk[..end]);
                self.field_done(&field)?;
                field.clear();
                self.field = field;
            }
            chunk = &chunk[end + 1..];
        }
        if self.field.len() + chunk.len() > MAX_FIELD {
            return Err(bad("a record longer than 1 MiB"));
        }
        self.field.extend_from_slice(chunk);
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<WorkTreeStatus> {
        if !self.field.is_empty() {
            return Err(bad("the output ends inside a record"));
        }
        if self.waiting_for_source.is_some() {
            return Err(bad("a rename without the path it came from"));
        }
        Ok(self.status)
    }

    fn field_done(&mut self, field: &[u8]) -> Result<()> {
        if let Some((staged, index)) = self.waiting_for_source.take() {
            let source = self.push_path(field)?;
            let list = if staged {
                &mut self.status.staged
            } else {
                &mut self.status.unstaged
            };
            list[index].old_path = Some(source);
            // The same record may also be in the other list (renamed in the index, then edited
            // on disk): that entry keeps no source path.
            return Ok(());
        }
        match field.first() {
            Some(b'#') => self.header(field),
            Some(b'1') => self.ordinary(field),
            Some(b'2') => self.renamed(field),
            Some(b'u') => self.unmerged(field),
            Some(b'?') => {
                let path = field
                    .strip_prefix(b"? ")
                    .ok_or_else(|| bad("an untracked record without a path"))?;
                let (path, is_folder) = match path.strip_suffix(b"/") {
                    Some(folder) => (folder, true),
                    None => (path, false),
                };
                if path.is_empty() {
                    return Err(bad("an untracked record without a path"));
                }
                let path = self.push_path(path)?;
                self.status.untracked.push((path, is_folder));
                Ok(())
            }
            // Ignored files are not asked for; skip them if a config shows them anyway.
            Some(b'!') => Ok(()),
            _ => Err(bad(format_args!(
                "an unknown record \"{}\"",
                String::from_utf8_lossy(&field[..field.len().min(40)])
            ))),
        }
    }

    fn header(&mut self, field: &[u8]) -> Result<()> {
        if let Some(oid) = field.strip_prefix(b"# branch.oid ") {
            self.status.head = match oid {
                b"(initial)" => None,
                hex => Some(parse_id(hex)?),
            };
        }
        Ok(())
    }

    /// `1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>`
    fn ordinary(&mut self, field: &[u8]) -> Result<()> {
        let parts = split(field, 9)?;
        let (xy, sub) = (parts[1], parts[2]);
        let modes = [
            parse_mode(parts[3])?,
            parse_mode(parts[4])?,
            parse_mode(parts[5])?,
        ];
        let ids = [parse_id(parts[6])?, parse_id(parts[7])?];
        let path = self.push_path(parts[8])?;
        self.two_sided(xy, sub, modes, ids, path, None)
    }

    /// `2 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <X><score> <path>`, then the source path.
    fn renamed(&mut self, field: &[u8]) -> Result<()> {
        let parts = split(field, 10)?;
        let (xy, sub) = (parts[1], parts[2]);
        let modes = [
            parse_mode(parts[3])?,
            parse_mode(parts[4])?,
            parse_mode(parts[5])?,
        ];
        let ids = [parse_id(parts[6])?, parse_id(parts[7])?];
        let score = parts[8]
            .get(1..)
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| digits.parse::<u8>().ok())
            .filter(|&n| n <= 100)
            .ok_or_else(|| bad("a rename without a score"))?;
        let path = self.push_path(parts[9])?;
        self.two_sided(xy, sub, modes, ids, path, Some(score))
    }

    /// The staged half (X) and the unstaged half (Y) of a `1` or `2` record.
    fn two_sided(
        &mut self,
        xy: &[u8],
        sub: &[u8],
        [head_mode, index_mode, disk_mode]: [u32; 3],
        [head_id, index_id]: [ObjectId; 2],
        path: (u32, u32),
        score: Option<u8>,
    ) -> Result<()> {
        let &[x, y] = xy else {
            return Err(bad("a status that is not two letters"));
        };
        let submodule = sub.first() == Some(&b'S');
        let side = |mode: u32, id: ObjectId| (mode != 0).then_some(id);
        if x != b'.' {
            let change = change_of(x)?;
            self.status.staged.push(Record {
                path,
                old_path: None,
                change,
                conflict: None,
                old_mode: head_mode,
                new_mode: index_mode,
                old_id: side(head_mode, head_id),
                new_id: side(index_mode, index_id),
                similarity: score.unwrap_or(0),
                submodule,
            });
            if matches!(change, StatusChange::Renamed | StatusChange::Copied) {
                self.waiting_for_source = Some((true, self.status.staged.len() - 1));
            }
        }
        if y != b'.' {
            let change = change_of(y)?;
            self.status.unstaged.push(Record {
                path,
                old_path: None,
                change,
                conflict: None,
                old_mode: index_mode,
                new_mode: disk_mode,
                old_id: side(index_mode, index_id),
                new_id: None,
                similarity: score.unwrap_or(0),
                submodule,
            });
            if matches!(change, StatusChange::Renamed | StatusChange::Copied) {
                if self.waiting_for_source.is_some() {
                    return Err(bad("a record renamed on both sides"));
                }
                self.waiting_for_source = Some((false, self.status.unstaged.len() - 1));
            }
        }
        match (score.is_some(), self.waiting_for_source.is_some()) {
            (true, false) => Err(bad("a rename record whose status is not a rename")),
            (false, true) => Err(bad("a rename in an ordinary record")),
            _ => Ok(()),
        }
    }

    /// `u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>`
    fn unmerged(&mut self, field: &[u8]) -> Result<()> {
        let parts = split(field, 11)?;
        let conflict = match parts[1] {
            b"DD" => Conflict::BothDeleted,
            b"AU" => Conflict::AddedByUs,
            b"UD" => Conflict::DeletedByThem,
            b"UA" => Conflict::AddedByThem,
            b"DU" => Conflict::DeletedByUs,
            b"AA" => Conflict::BothAdded,
            b"UU" => Conflict::BothModified,
            other => {
                return Err(bad(format_args!(
                    "an unknown conflict \"{}\"",
                    String::from_utf8_lossy(other)
                )))
            }
        };
        let ours_mode = parse_mode(parts[4])?;
        let disk_mode = parse_mode(parts[6])?;
        for mode in [parts[3], parts[5]] {
            parse_mode(mode)?;
        }
        let ours = parse_id(parts[8])?;
        for id in [parts[7], parts[9]] {
            parse_id(id)?;
        }
        let path = self.push_path(parts[10])?;
        self.status.unstaged.push(Record {
            path,
            old_path: None,
            change: StatusChange::Conflicted,
            conflict: Some(conflict),
            old_mode: ours_mode,
            new_mode: disk_mode,
            old_id: (ours_mode != 0).then_some(ours),
            new_id: None,
            similarity: 0,
            submodule: parts[2].first() == Some(&b'S'),
        });
        Ok(())
    }

    fn push_path(&mut self, path: &[u8]) -> Result<(u32, u32)> {
        if path.is_empty() {
            return Err(bad("an empty path"));
        }
        let start = u32::try_from(self.status.paths.len())
            .ok()
            .filter(|start| start.checked_add(path.len() as u32).is_some())
            .ok_or_else(|| bad("more than 4 GiB of paths"))?;
        self.status.paths.extend_from_slice(path);
        Ok((start, path.len() as u32))
    }
}

/// Splits a record into `n` space-separated parts, the last one (the path) taking the rest.
fn split(field: &[u8], n: usize) -> Result<Vec<&[u8]>> {
    let parts: Vec<&[u8]> = field.splitn(n, |&b| b == b' ').collect();
    if parts.len() != n || parts.iter().any(|p| p.is_empty()) {
        return Err(bad(format_args!(
            "a record with {} fields instead of {n}",
            parts.len()
        )));
    }
    Ok(parts)
}

fn change_of(letter: u8) -> Result<StatusChange> {
    Ok(match letter {
        b'A' => StatusChange::Added,
        b'M' => StatusChange::Modified,
        b'D' => StatusChange::Deleted,
        b'R' => StatusChange::Renamed,
        b'C' => StatusChange::Copied,
        b'T' => StatusChange::TypeChanged,
        other => {
            return Err(bad(format_args!(
                "an unknown status letter \"{}\"",
                char::from(other).escape_default()
            )))
        }
    })
}

/// An octal mode of up to six digits.
fn parse_mode(text: &[u8]) -> Result<u32> {
    if text.is_empty() || text.len() > 6 {
        return Err(bad("a mode that is not six octal digits"));
    }
    text.iter().try_fold(0u32, |mode, &digit| match digit {
        b'0'..=b'7' => Ok(mode * 8 + u32::from(digit - b'0')),
        _ => Err(bad("a mode that is not six octal digits")),
    })
}

fn parse_id(text: &[u8]) -> Result<ObjectId> {
    ObjectId::from_hex_bytes(text).map_err(|e| Error::object_id(COMMAND, e))
}

fn bad(detail: impl std::fmt::Display) -> Error {
    Error::malformed_output(COMMAND, detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H1: &str = "1111111111111111111111111111111111111111";
    const H2: &str = "2222222222222222222222222222222222222222";
    const H3: &str = "3333333333333333333333333333333333333333";
    const Z: &str = "0000000000000000000000000000000000000000";

    fn output() -> Vec<u8> {
        let mut out = Vec::new();
        for record in [
            format!("# branch.oid {H1}"),
            "# branch.head main".to_string(),
            "# stash 3".to_string(),
            format!("1 A. N... 000000 100644 100644 {Z} {H2} added.txt"),
            format!("1 .M N... 100644 100644 100755 {H1} {H1} both ways.txt"),
            format!("1 MD N... 100644 100644 000000 {H1} {H2} staged-then-gone.txt"),
            format!("2 R. N... 100644 100644 100644 {H1} {H1} R87 new name.txt"),
            "old name.txt".to_string(),
            format!("1 .M SC.. 160000 160000 160000 {H1} {H1} sub"),
            format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} clash.txt"),
            format!("u DU N... 100644 000000 100644 100644 {H1} {Z} {H3} theirs-only.txt"),
            "? folder/".to_string(),
            "? loose.txt".to_string(),
            "! ignored.txt".to_string(),
        ] {
            out.extend_from_slice(record.as_bytes());
            out.push(0);
        }
        out
    }

    fn parse_in_pieces(out: &[u8], piece: usize) -> WorkTreeStatus {
        let mut parser = StatusParser::default();
        for chunk in out.chunks(piece) {
            parser.feed(chunk).unwrap();
        }
        parser.finish().unwrap()
    }

    fn id(text: &str) -> ObjectId {
        ObjectId::from_hex(text).unwrap()
    }

    fn paths<'a>(entries: impl Iterator<Item = StatusEntry<'a>>) -> Vec<String> {
        entries
            .map(|e| String::from_utf8_lossy(e.path()).into_owned())
            .collect()
    }

    #[test]
    fn every_record_kind_is_read_whatever_the_pieces() {
        let out = output();
        for piece in [1, 2, 7, 64, out.len()] {
            let s = parse_in_pieces(&out, piece);
            assert_eq!(s.head(), Some(id(H1)), "piece {piece}");
            assert_eq!(
                paths(s.staged()),
                ["added.txt", "staged-then-gone.txt", "new name.txt"],
                "piece {piece}"
            );
            assert_eq!(
                paths(s.unstaged()),
                [
                    "both ways.txt",
                    "staged-then-gone.txt",
                    "sub",
                    "clash.txt",
                    "theirs-only.txt"
                ],
                "piece {piece}"
            );
            let untracked: Vec<_> = s.untracked().map(|u| (u.path, u.is_folder)).collect();
            assert_eq!(
                untracked,
                [(&b"folder"[..], true), (&b"loose.txt"[..], false)]
            );
            assert_eq!(
                s.counts(),
                StatusCounts {
                    staged: 3,
                    unstaged: 5,
                    untracked: 2,
                    conflicted: 2
                }
            );
        }
    }

    #[test]
    fn sides_modes_and_ids_follow_the_list() {
        let s = parse_in_pieces(&output(), 5);
        let staged: Vec<_> = s.staged().collect();
        assert_eq!(staged[0].change(), StatusChange::Added);
        assert_eq!(
            (staged[0].old_blob(), staged[0].new_blob()),
            (None, Some(id(H2)))
        );
        assert_eq!((staged[0].old_mode(), staged[0].new_mode()), (0, 0o100644));
        assert_eq!(staged[1].change(), StatusChange::Modified);
        assert_eq!(
            (staged[1].old_blob(), staged[1].new_blob()),
            (Some(id(H1)), Some(id(H2)))
        );
        assert_eq!(staged[2].change(), StatusChange::Renamed);
        assert_eq!(staged[2].old_path(), Some(&b"old name.txt"[..]));
        assert_eq!(staged[2].similarity(), Some(87));

        let unstaged: Vec<_> = s.unstaged().collect();
        assert_eq!(unstaged[0].change(), StatusChange::Modified);
        assert_eq!(
            (unstaged[0].old_mode(), unstaged[0].new_mode()),
            (0o100644, 0o100755)
        );
        assert_eq!(
            (unstaged[0].old_blob(), unstaged[0].new_blob()),
            (Some(id(H1)), None)
        );
        assert_eq!(unstaged[1].change(), StatusChange::Deleted);
        assert_eq!(
            (unstaged[1].old_blob(), unstaged[1].new_mode()),
            (Some(id(H2)), 0)
        );
        assert!(unstaged[2].is_submodule());
        assert_eq!(unstaged[3].change(), StatusChange::Conflicted);
        assert_eq!(unstaged[3].conflict(), Some(Conflict::BothModified));
        assert_eq!(unstaged[3].old_blob(), Some(id(H2)), "ours is stage 2");
        assert_eq!(unstaged[4].conflict(), Some(Conflict::DeletedByUs));
        assert_eq!((unstaged[4].old_blob(), unstaged[4].old_mode()), (None, 0));
        assert_eq!(unstaged[4].new_mode(), 0o100644);
    }

    #[test]
    fn the_recorded_sizes_come_from_the_debug_lines() {
        let out =
            b".gitattributes\0  ctime: 1:2\n  mtime: 1:2\n  dev: 1\tino: 2\n  uid: 5\tgid: 20\n\
                    size: 22\tflags: 0\nbig bin\0  ctime: 1:2\n  mtime: 1:2\n  dev: 1\tino: 2\n\
                    uid: 5\tgid: 20\n  size: 26\tflags: 0\n";
        let mut sizes = std::collections::HashMap::new();
        parse_debug_sizes(out, &mut sizes).unwrap();
        assert_eq!(sizes.get(&b".gitattributes"[..]), Some(&22));
        assert_eq!(sizes.get(&b"big bin"[..]), Some(&26));
        let mut sizes = std::collections::HashMap::new();
        assert!(parse_debug_sizes(b"a\0  ctime: 1\n", &mut sizes).is_err());
        assert!(parse_debug_sizes(b"a", &mut sizes).is_err());
    }

    #[test]
    fn an_unborn_head_has_no_id() {
        let s = parse_in_pieces(b"# branch.oid (initial)\0# branch.head main\0", 3);
        assert_eq!(s.head(), None);
        assert!(s.is_clean());
    }

    #[test]
    fn malformed_records_are_errors() {
        for bad in [
            &b"1 .M N... 100644\0"[..],
            b"x what\0",
            b"1 .M N... 100644 100644 100644 nothex nothex a.txt\0",
            b"2 R. N... 100644 100644 100644 1111111111111111111111111111111111111111 \
              1111111111111111111111111111111111111111 R50 new.txt\0",
            b"u ZZ N... 100644 100644 100644 100644 1111111111111111111111111111111111111111 \
              1111111111111111111111111111111111111111 1111111111111111111111111111111111111111 \
              a.txt\0",
            b"? unterminated",
        ] {
            let mut parser = StatusParser::default();
            let result = parser.feed(bad).and_then(|_| parser.finish());
            assert!(result.is_err(), "{:?}", String::from_utf8_lossy(bad));
        }
    }
}
