//! Reading working files ourselves, the way Git sees them: never following a symlink (neither
//! the file itself nor a folder on the way to it), never opening anything but a regular file
//! (a named pipe would block), and never reading more than a cap.

use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// What is at a tracked path on disk, as Git would see it.
#[derive(Debug)]
pub(crate) enum OnDisk {
    /// Nothing there, or a folder on the way is a symlink or not a folder (Git reports the path
    /// as deleted then).
    Absent,
    /// A regular file, with its metadata from `lstat`.
    File(PathBuf, Metadata),
    /// A symlink: Git stores its target as the content.
    Symlink(PathBuf, Metadata),
    /// A folder (for a tracked file: a type change; for a submodule: its checkout).
    Folder,
    /// A named pipe, a socket or a device: never opened.
    Other,
}

/// The real path of `path` (bytes as Git has them, `/`-separated, relative to `top`), checked
/// component by component without following symlinks. `None` if a component is empty, `.`, `..`
/// or (on Windows) not UTF-8 or holding a `\` or `:`.
pub(crate) fn join(top: &Path, path: &[u8]) -> Option<PathBuf> {
    let mut out = top.to_path_buf();
    for part in path.split(|&b| b == b'/') {
        if part.is_empty() || part == b"." || part == b".." {
            return None;
        }
        out.push(component(part)?);
    }
    Some(out)
}

#[cfg(unix)]
fn component(part: &[u8]) -> Option<&std::ffi::OsStr> {
    use std::os::unix::ffi::OsStrExt;
    Some(std::ffi::OsStr::from_bytes(part))
}

#[cfg(not(unix))]
fn component(part: &[u8]) -> Option<&std::ffi::OsStr> {
    let text = std::str::from_utf8(part).ok()?;
    if text.contains(['\\', ':']) {
        return None;
    }
    Some(std::ffi::OsStr::new(text))
}

/// What is at `path` below `top`, without following any symlink: every folder on the way must
/// be a real folder.
pub(crate) fn look(top: &Path, path: &[u8]) -> io::Result<OnDisk> {
    let Some(full) = join(top, path) else {
        return Ok(OnDisk::Absent);
    };
    let mut at = top.to_path_buf();
    let parts: Vec<&[u8]> = path.split(|&b| b == b'/').collect();
    for part in &parts[..parts.len() - 1] {
        at.push(component(part).expect("checked by join"));
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.file_type().is_dir() => {}
            Ok(_) => return Ok(OnDisk::Absent),
            Err(e) if is_absent(&e) => return Ok(OnDisk::Absent),
            Err(e) => return Err(e),
        }
    }
    let meta = match std::fs::symlink_metadata(&full) {
        Ok(meta) => meta,
        Err(e) if is_absent(&e) => return Ok(OnDisk::Absent),
        Err(e) => return Err(e),
    };
    let kind = meta.file_type();
    Ok(if kind.is_symlink() {
        OnDisk::Symlink(full, meta)
    } else if kind.is_file() {
        OnDisk::File(full, meta)
    } else if kind.is_dir() {
        OnDisk::Folder
    } else {
        OnDisk::Other
    })
}

fn is_absent(e: &io::Error) -> bool {
    // A file where a folder was expected is `NotADirectory` on some systems.
    e.kind() == io::ErrorKind::NotFound || e.raw_os_error() == Some(20)
}

/// What reading a file ended with.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Bounded {
    /// All of it.
    Data(Vec<u8>),
    /// More than the cap: only the fact is kept.
    TooLarge,
}

/// Reads at most `cap` bytes from `reader`, and one more to know whether there was more. The
/// size the file had when it was looked at does not matter: a file that grows or shrinks while
/// it is read gives what was read, and a file that grows past the cap is too large.
pub(crate) fn read_bounded(reader: impl Read, cap: u64) -> io::Result<Bounded> {
    let mut data = Vec::new();
    reader.take(cap.saturating_add(1)).read_to_end(&mut data)?;
    Ok(if data.len() as u64 > cap {
        Bounded::TooLarge
    } else {
        Bounded::Data(data)
    })
}

/// Opens the regular file `path` for reading, refusing to follow a symlink put there since it
/// was looked at, and checks that what was opened is still a regular file.
pub(crate) fn open_regular(path: &Path) -> io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(NO_FOLLOW | NON_BLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: open a symlink or junction itself, not what it names.
        options.custom_flags(0x0020_0000);
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    if !meta.file_type().is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path is no longer a regular file",
        ));
    }
    Ok(file)
}

// `O_NOFOLLOW` (the last component must not be a symlink) and `O_NONBLOCK` (a named pipe put
// there does not block the open; no effect on a regular file). Their values differ by system.
#[cfg(any(target_os = "macos", target_os = "ios"))]
const NO_FOLLOW: i32 = 0x0100;
#[cfg(any(target_os = "macos", target_os = "ios"))]
const NON_BLOCK: i32 = 0x0004;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "ios"))))]
const NO_FOLLOW: i32 = 0o400000;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "ios"))))]
const NON_BLOCK: i32 = 0o4000;

/// The content Git stores for a symlink: its target, `/`-separated.
pub(crate) fn link_target(path: &Path) -> io::Result<Vec<u8>> {
    let target = std::fs::read_link(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(target.as_os_str().as_bytes().to_vec())
    }
    #[cfg(not(unix))]
    {
        Ok(target.to_string_lossy().replace('\\', "/").into_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_stops_one_byte_past_the_cap() {
        assert_eq!(
            read_bounded(&b"12345"[..], 5).unwrap(),
            Bounded::Data(b"12345".to_vec())
        );
        assert_eq!(read_bounded(&b"123456"[..], 5).unwrap(), Bounded::TooLarge);
        assert_eq!(
            read_bounded(&b""[..], 0).unwrap(),
            Bounded::Data(Vec::new())
        );
    }

    /// A file that keeps growing while it is read (a log being written): the read ends at the cap
    /// instead of following it.
    #[test]
    fn a_file_that_grows_while_it_is_read_is_cut_at_the_cap() {
        struct Endless(u64);
        impl Read for Endless {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.0 += buf.len() as u64;
                buf.fill(b'x');
                Ok(buf.len())
            }
        }
        let mut source = Endless(0);
        assert_eq!(read_bounded(&mut source, 1000).unwrap(), Bounded::TooLarge);
        assert!(source.0 <= 1001 + 8192, "read {} bytes", source.0);
    }

    #[test]
    fn paths_that_leave_the_work_tree_are_refused() {
        let top = Path::new("top");
        assert!(join(top, b"a/b.txt").is_some());
        for bad in [&b""[..], b"/a", b"a//b", b"../x", b"a/../b", b"./a", b"a/."] {
            assert!(
                join(top, bad).is_none(),
                "{:?}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    fn temp(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gitmedussa-disk-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn files_folders_and_absent_paths_are_told_apart() {
        let top = temp("kinds");
        std::fs::create_dir_all(top.join("dir")).unwrap();
        std::fs::write(top.join("dir").join("f.txt"), "f").unwrap();
        std::fs::write(top.join("plain"), "p").unwrap();
        assert!(matches!(
            look(&top, b"dir/f.txt").unwrap(),
            OnDisk::File(..)
        ));
        assert!(matches!(look(&top, b"dir").unwrap(), OnDisk::Folder));
        assert!(matches!(look(&top, b"missing").unwrap(), OnDisk::Absent));
        assert!(matches!(
            look(&top, b"dir/missing/x").unwrap(),
            OnDisk::Absent
        ));
        // A file where a folder is expected.
        assert!(matches!(look(&top, b"plain/x").unwrap(), OnDisk::Absent));
        let _ = std::fs::remove_dir_all(&top);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_never_followed() {
        let top = temp("links");
        let outside = temp("links-outside");
        std::fs::write(outside.join("secret"), "secret").unwrap();
        std::os::unix::fs::symlink(&outside, top.join("linked-dir")).unwrap();
        std::os::unix::fs::symlink(outside.join("secret"), top.join("link")).unwrap();
        // A folder on the way that is a symlink: Git does not look through it.
        assert!(matches!(
            look(&top, b"linked-dir/secret").unwrap(),
            OnDisk::Absent
        ));
        // The file itself is a symlink: its target is the content.
        let OnDisk::Symlink(path, _) = look(&top, b"link").unwrap() else {
            panic!("expected a symlink");
        };
        assert_eq!(
            link_target(&path).unwrap(),
            outside.join("secret").as_os_str().as_encoded_bytes()
        );
        // Opening it as a regular file is refused.
        assert!(open_regular(&path).is_err());
        let _ = std::fs::remove_dir_all(&top);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn a_named_pipe_is_never_opened() {
        let top = temp("fifo");
        let fifo = top.join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        assert!(matches!(look(&top, b"pipe").unwrap(), OnDisk::Other));
        // Even opened directly, it neither blocks nor passes as a file. A time limit turns a
        // regression into a failure instead of a hang.
        let (tx, rx) = std::sync::mpsc::channel();
        let opened = fifo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(open_regular(&opened).is_err());
        });
        let refused = rx.recv_timeout(std::time::Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(&top);
        assert!(refused.expect("opening the named pipe blocked"));
    }
}
