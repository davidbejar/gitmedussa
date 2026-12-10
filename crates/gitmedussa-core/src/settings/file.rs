//! Reading and writing the settings file on the disk.
//!
//! Every disk call goes through the small [`Fs`] trait, so that a test can record the paths it is
//! given and pin that nothing outside the settings folder is ever touched.
//!
//! A write is atomic: the text goes to a new file of its own in the same folder (named after the
//! process and a counter, so two running copies of the program never share one), is flushed to
//! the disk, and is then renamed over the settings file. A reader sees the old file or the new
//! one, never half of one. Two copies writing at once end with the last one's text (last writer
//! wins). On Windows `rename` replaces an existing file; if the file is briefly held open by
//! another program (a virus scanner) the rename is tried again a few times.

use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use super::text::MAX_FILE_BYTES;

/// The disk calls the store makes.
pub(super) trait Fs {
    /// Makes the folder and its parents.
    fn create_dir_all(&self, folder: &Path) -> io::Result<()>;
    /// Makes a new file (it must not exist), writes `bytes` and flushes them to the disk.
    fn write_new(&self, file: &Path, bytes: &[u8]) -> io::Result<()>;
    /// Renames `from` to `to`, replacing `to` if it exists.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Removes a file.
    fn remove_file(&self, file: &Path) -> io::Result<()>;
}

/// The real disk.
pub(super) struct RealFs;

impl Fs for RealFs {
    fn create_dir_all(&self, folder: &Path) -> io::Result<()> {
        // The file lists the user's repositories: only the user may enter the folders made.
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(folder)
    }

    fn write_new(&self, file: &Path, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(file)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn remove_file(&self, file: &Path) -> io::Result<()> {
        std::fs::remove_file(file)
    }
}

/// Writes `bytes` as the file `name` in `folder`, atomically; see the module documentation.
/// `name` must be a plain file name.
pub(super) fn write_atomic(fs: &dyn Fs, folder: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    fs.create_dir_all(folder)?;
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let temp = folder.join(format!(
        "{name}.{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(error) = fs.write_new(&temp, bytes) {
        let _ = fs.remove_file(&temp);
        return Err(error);
    }
    let target = folder.join(name);
    let mut attempt = 0;
    loop {
        match fs.rename(&temp, &target) {
            Ok(()) => return Ok(()),
            // Another program (a virus scanner) can hold the target open for a moment.
            Err(error) if attempt < 3 && is_held_open(&error) => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(error) => {
                let _ = fs.remove_file(&temp);
                return Err(error);
            }
        }
    }
}

/// Whether a failed rename may be a program holding the target open for a moment: access denied,
/// or on Windows a sharing violation (error 32), which `std` does not give its own kind.
fn is_held_open(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied
        || (cfg!(windows) && error.raw_os_error() == Some(32))
}

/// What reading the settings file found.
#[derive(Debug)]
pub(super) enum FileRead {
    /// There is no file.
    Missing,
    /// The whole content.
    Bytes(Vec<u8>),
    /// The file is bigger than [`MAX_FILE_BYTES`]; none of it was kept.
    TooLarge,
    /// The file could not be read (a folder in its place, no permission, a failing disk).
    Unreadable(io::ErrorKind),
}

/// Reads `file` in one go, at most [`MAX_FILE_BYTES`].
pub(super) fn read_file(file: &Path) -> FileRead {
    // Opening a named pipe waits for a writer, and a device never ends: only a plain file is read.
    match std::fs::metadata(file) {
        Ok(meta) if !meta.is_file() => return FileRead::Unreadable(io::ErrorKind::InvalidInput),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return FileRead::Missing,
        _ => {}
    }
    let open = match std::fs::File::open(file) {
        Ok(open) => open,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return FileRead::Missing,
        Err(error) => return FileRead::Unreadable(error.kind()),
    };
    let size = open.metadata().map_or(0, |meta| meta.len());
    let hint = usize::try_from(size).unwrap_or(0).min(MAX_FILE_BYTES);
    let mut bytes = Vec::with_capacity(hint + 1);
    match open.take(MAX_FILE_BYTES as u64 + 1).read_to_end(&mut bytes) {
        Ok(_) if bytes.len() > MAX_FILE_BYTES => FileRead::TooLarge,
        Ok(_) => FileRead::Bytes(bytes),
        Err(error) => FileRead::Unreadable(error.kind()),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::test_support::TempDir;
    use std::cell::RefCell;
    use std::path::PathBuf;

    /// The real disk, remembering every path it is given.
    #[derive(Default)]
    pub(in crate::settings) struct Recording {
        pub calls: RefCell<Vec<(String, PathBuf)>>,
        pub fail_rename: bool,
        /// How many renames fail with `PermissionDenied` before one may succeed.
        pub denied_renames: std::cell::Cell<u32>,
        pub fail_write: bool,
    }

    impl Fs for Recording {
        fn create_dir_all(&self, folder: &Path) -> io::Result<()> {
            self.calls.borrow_mut().push(("dir".into(), folder.into()));
            RealFs.create_dir_all(folder)
        }
        fn write_new(&self, file: &Path, bytes: &[u8]) -> io::Result<()> {
            self.calls.borrow_mut().push(("write".into(), file.into()));
            if self.fail_write {
                return Err(io::Error::other("disk full"));
            }
            RealFs.write_new(file, bytes)
        }
        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            self.calls
                .borrow_mut()
                .push(("rename-from".into(), from.into()));
            self.calls
                .borrow_mut()
                .push(("rename-to".into(), to.into()));
            if self.fail_rename {
                return Err(io::Error::other("rename refused"));
            }
            if self.denied_renames.get() > 0 {
                self.denied_renames.set(self.denied_renames.get() - 1);
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            RealFs.rename(from, to)
        }
        fn remove_file(&self, file: &Path) -> io::Result<()> {
            self.calls.borrow_mut().push(("remove".into(), file.into()));
            RealFs.remove_file(file)
        }
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn a_write_makes_the_folder_and_leaves_one_file() {
        let dir = TempDir::new("settings-write");
        let folder = dir.path().join("deep").join("gitMedussa");
        write_atomic(&RealFs, &folder, "settings.txt", b"hello").unwrap();
        assert_eq!(
            std::fs::read(folder.join("settings.txt")).unwrap(),
            b"hello"
        );
        assert_eq!(
            names(&folder),
            ["settings.txt"],
            "no temporary file is left"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_file_and_the_folders_made_are_for_the_user_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("settings-mode");
        let folder = dir.path().join("deep").join("gitMedussa");
        write_atomic(&RealFs, &folder, "settings.txt", b"hello").unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&folder.join("settings.txt")), 0o600);
        assert_eq!(mode(&folder), 0o700);
        assert_eq!(mode(folder.parent().unwrap()), 0o700);
    }

    #[test]
    fn a_write_replaces_an_existing_file() {
        let dir = TempDir::new("settings-replace");
        write_atomic(&RealFs, dir.path(), "settings.txt", b"one").unwrap();
        write_atomic(&RealFs, dir.path(), "settings.txt", b"two, longer").unwrap();
        write_atomic(&RealFs, dir.path(), "settings.txt", b"3").unwrap();
        assert_eq!(
            std::fs::read(dir.path().join("settings.txt")).unwrap(),
            b"3"
        );
        assert_eq!(names(dir.path()), ["settings.txt"]);
    }

    #[test]
    fn a_failed_rename_keeps_the_old_file_and_removes_the_temporary_one() {
        let dir = TempDir::new("settings-fail");
        write_atomic(&RealFs, dir.path(), "settings.txt", b"old").unwrap();
        let fs = Recording {
            fail_rename: true,
            ..Recording::default()
        };
        assert!(write_atomic(&fs, dir.path(), "settings.txt", b"new").is_err());
        assert_eq!(
            std::fs::read(dir.path().join("settings.txt")).unwrap(),
            b"old"
        );
        assert_eq!(names(dir.path()), ["settings.txt"]);
    }

    #[test]
    fn a_rename_held_up_for_a_moment_is_tried_again() {
        let dir = TempDir::new("settings-retry");
        let fs = Recording::default();
        fs.denied_renames.set(2);
        write_atomic(&fs, dir.path(), "settings.txt", b"new").unwrap();
        assert_eq!(
            std::fs::read(dir.path().join("settings.txt")).unwrap(),
            b"new"
        );
        assert_eq!(names(dir.path()), ["settings.txt"]);
    }

    #[test]
    fn a_rename_that_stays_refused_gives_up_and_leaves_no_temporary_file() {
        let dir = TempDir::new("settings-refused");
        write_atomic(&RealFs, dir.path(), "settings.txt", b"old").unwrap();
        let fs = Recording::default();
        fs.denied_renames.set(100);
        let error = write_atomic(&fs, dir.path(), "settings.txt", b"new").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            std::fs::read(dir.path().join("settings.txt")).unwrap(),
            b"old"
        );
        assert_eq!(names(dir.path()), ["settings.txt"]);
    }

    #[test]
    fn a_failed_temporary_write_is_cleaned_up_and_never_renamed() {
        let dir = TempDir::new("settings-write-fails");
        let fs = Recording {
            fail_write: true,
            ..Recording::default()
        };
        assert!(write_atomic(&fs, dir.path(), "settings.txt", b"new").is_err());
        let calls = fs.calls.borrow();
        let kinds: Vec<&str> = calls.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(kinds, ["dir", "write", "remove"]);
        assert_eq!(
            calls[1].1, calls[2].1,
            "the file it made is the file it removes"
        );
    }

    #[test]
    fn a_folder_in_place_of_the_file_is_an_error_and_nothing_is_left() {
        let dir = TempDir::new("settings-dir-in-place");
        std::fs::create_dir(dir.path().join("settings.txt")).unwrap();
        assert!(write_atomic(&RealFs, dir.path(), "settings.txt", b"x").is_err());
        assert_eq!(names(dir.path()), ["settings.txt"]);
    }

    #[test]
    fn a_write_only_touches_paths_inside_the_folder() {
        let dir = TempDir::new("settings-inside");
        let folder = dir.path().join("gitMedussa");
        let fs = Recording::default();
        write_atomic(&fs, &folder, "settings.txt", b"x").unwrap();
        let calls = fs.calls.borrow();
        let kinds: Vec<&str> = calls.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(kinds, ["dir", "write", "rename-from", "rename-to"]);
        for (kind, path) in calls.iter() {
            assert!(path.starts_with(&folder), "{kind} {path:?}");
        }
        assert_eq!(calls[3].1, folder.join("settings.txt"));
        assert_eq!(calls[1].1.parent(), Some(folder.as_path()));
        assert_ne!(
            calls[1].1, calls[3].1,
            "the temporary file has its own name"
        );
    }

    #[test]
    fn many_writers_and_a_reader_never_see_a_torn_file() {
        let dir = TempDir::new("settings-race");
        let folder = dir.path().to_path_buf();
        write_atomic(&RealFs, &folder, "settings.txt", &[b'a'; 4000]).unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = {
            let (folder, stop) = (folder.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut reads = 0u32;
                while !stop.load(Ordering::Relaxed) {
                    let bytes = std::fs::read(folder.join("settings.txt")).expect("always there");
                    assert_eq!(bytes.len(), 4000, "a torn or empty file");
                    assert!(bytes.iter().all(|b| *b == bytes[0]), "a mixed file");
                    reads += 1;
                }
                reads
            })
        };
        let writers: Vec<_> = (0..4u8)
            .map(|n| {
                let folder = folder.clone();
                std::thread::spawn(move || {
                    for _ in 0..40 {
                        write_atomic(&RealFs, &folder, "settings.txt", &[b'b' + n; 4000]).unwrap();
                    }
                })
            })
            .collect();
        for w in writers {
            w.join().unwrap();
        }
        stop.store(true, Ordering::Relaxed);
        assert!(reader.join().unwrap() > 0);
        assert_eq!(names(&folder), ["settings.txt"]);
    }

    #[test]
    fn reading_tells_the_cases_apart() {
        let dir = TempDir::new("settings-read");
        let file = dir.path().join("settings.txt");
        assert!(matches!(read_file(&file), FileRead::Missing));
        std::fs::write(&file, b"").unwrap();
        assert!(matches!(read_file(&file), FileRead::Bytes(b) if b.is_empty()));
        std::fs::write(&file, b"\xff\xfe not utf8").unwrap();
        assert!(matches!(read_file(&file), FileRead::Bytes(b) if b.len() == 11));
        std::fs::write(&file, vec![b'x'; MAX_FILE_BYTES]).unwrap();
        assert!(matches!(read_file(&file), FileRead::Bytes(b) if b.len() == MAX_FILE_BYTES));
        std::fs::write(&file, vec![b'x'; MAX_FILE_BYTES + 1]).unwrap();
        assert!(matches!(read_file(&file), FileRead::TooLarge));
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(matches!(read_file(&file), FileRead::Unreadable(_)));
    }

    /// A named pipe at the path must not hang the start: `open` on one blocks until a writer comes.
    #[cfg(unix)]
    #[test]
    fn a_pipe_in_place_of_the_file_does_not_hang_the_read() {
        let dir = TempDir::new("settings-fifo");
        let file = dir.path().join("settings.txt");
        let made = std::process::Command::new("mkfifo").arg(&file).status();
        if !matches!(made, Ok(status) if status.success()) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let path = file.clone();
        std::thread::spawn(move || {
            let _ = tx.send(matches!(read_file(&path), FileRead::Unreadable(_)));
        });
        let answered = rx.recv_timeout(std::time::Duration::from_secs(3));
        // Let a read that is stuck on the pipe go, so the test process can end.
        let unstick = file.clone();
        std::thread::spawn(move || {
            let _ = std::fs::OpenOptions::new().write(true).open(unstick);
        });
        assert_eq!(answered, Ok(true), "a pipe is not a settings file");
    }
}
