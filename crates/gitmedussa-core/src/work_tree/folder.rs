//! The files inside one untracked folder, listed when the user opens its row.

use std::io::Read;

use crate::error::{Error, Result};
use crate::git::{Repository, WorkTreeSubcommand};

use super::disk::join;
use super::status::{path_arg, UntrackedEntry};

/// The files of one untracked folder, at most the limit asked for, and how many there are in
/// all. Made by [`untracked_files`].
#[derive(Clone, Debug, Default)]
pub struct UntrackedFolder {
    paths: Vec<u8>,
    entries: Vec<((u32, u32), bool)>,
    total: usize,
}

impl UntrackedFolder {
    /// The files listed, in Git's order (at most the limit).
    pub fn files(&self) -> impl ExactSizeIterator<Item = UntrackedEntry<'_>> + '_ {
        self.entries
            .iter()
            .map(|&((start, len), is_folder)| UntrackedEntry {
                path: &self.paths[start as usize..(start + len) as usize],
                is_folder,
            })
    }

    /// All the files in the folder, listed or not.
    pub fn total(&self) -> usize {
        self.total
    }

    /// The files past the limit: the "and N more" of the list.
    pub fn more(&self) -> usize {
        self.total - self.entries.len()
    }
}

/// The untracked files inside `folder` (a path from an untracked entry with
/// [`is_folder`](UntrackedEntry::is_folder), without a trailing `/`), and nothing outside it.
/// Ignored files are left out. At most `limit` are kept, in Git's order; the rest are counted
/// ([`UntrackedFolder::more`]). A repository nested inside the folder is one entry, a folder.
///
/// `None` when the repository has no work tree gitMedussa reads (see
/// [`Repository::readable_work_tree`]). A `folder` that is empty, absolute, or holds an empty,
/// `.` or `..` part is an error.
///
/// One run, through the working-tree builder (so a filter never runs), read as it arrives:
///
/// ```text
/// git --literal-pathspecs ls-files --others --exclude-standard -z -- <folder>/
/// ```
pub fn untracked_files(
    repo: &Repository,
    folder: &[u8],
    limit: usize,
) -> Result<Option<UntrackedFolder>> {
    let Some(top) = repo.readable_work_tree() else {
        return Ok(None);
    };
    if join(top, folder).is_none() {
        return Err(Error::GitIo {
            command: COMMAND.to_string(),
            detail: format!(
                "\"{}\" is not a folder inside the work tree",
                String::from_utf8_lossy(folder)
            ),
        });
    }
    let mut pathspec = folder.to_vec();
    pathspec.push(b'/');
    let mut stream = repo
        .work_tree_command(WorkTreeSubcommand::LsFiles)?
        .args(["--others", "--exclude-standard", "-z", "--"])
        .arg(path_arg(&pathspec)?)
        .stream()?;
    let label = stream.label().to_string();
    let mut listing = UntrackedFolder::default();
    let mut field = Vec::new();
    let mut block = vec![0u8; 64 * 1024];
    loop {
        let n = match stream.read(&mut block) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(Error::git_io(label, &e)),
        };
        let mut chunk = &block[..n];
        while let Some(end) = chunk.iter().position(|&b| b == 0) {
            field.extend_from_slice(&chunk[..end]);
            listing.add(&field, limit)?;
            field.clear();
            chunk = &chunk[end + 1..];
        }
        if field.len() + chunk.len() > MAX_FIELD {
            return Err(Error::malformed_output(COMMAND, "a path longer than 1 MiB"));
        }
        field.extend_from_slice(chunk);
    }
    stream.finish()?;
    if !field.is_empty() {
        return Err(Error::malformed_output(
            COMMAND,
            "the output ends inside a path",
        ));
    }
    Ok(Some(listing))
}

/// The words for errors of the listing.
const COMMAND: &str = "git ls-files";

/// Longest single path accepted, a guard against an endless field.
const MAX_FIELD: usize = 1 << 20;

impl UntrackedFolder {
    fn add(&mut self, path: &[u8], limit: usize) -> Result<()> {
        if path.is_empty() {
            return Err(Error::malformed_output(COMMAND, "an empty path"));
        }
        self.total += 1;
        if self.entries.len() >= limit {
            return Ok(());
        }
        let (path, is_folder) = match path.strip_suffix(b"/") {
            Some(folder) => (folder, true),
            None => (path, false),
        };
        let start = u32::try_from(self.paths.len())
            .ok()
            .filter(|start| start.checked_add(path.len() as u32).is_some())
            .ok_or_else(|| Error::malformed_output(COMMAND, "more than 4 GiB of paths"))?;
        self.paths.extend_from_slice(path);
        self.entries.push(((start, path.len() as u32), is_folder));
        Ok(())
    }
}
