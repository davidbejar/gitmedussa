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
//! another program (a virus scanner) the rename is tried again a few times. A read meets the same
//! moment (opening a file that is being replaced can fail with access denied) and is tried
//! again the same way.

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
    /// Whether anything is at `path`, a link itself included (a dangling link is something).
    /// The link is not followed.
    fn exists(&self, path: &Path) -> io::Result<bool>;
    /// The entries of `folder`: each name, and whether it is a plain file (a link is not).
    fn list(&self, folder: &Path) -> io::Result<Vec<(String, bool)>>;
    /// Reads at most `max_bytes` and one byte more (so a caller can tell a file that is too big)
    /// from `file`, which must be a plain file: anything else is `InvalidInput`.
    fn read(&self, file: &Path, max_bytes: usize) -> io::Result<Vec<u8>>;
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

    fn exists(&self, path: &Path) -> io::Result<bool> {
        match std::fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn list(&self, folder: &Path) -> io::Result<Vec<(String, bool)>> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            // `file_type` does not follow a link.
            let plain = entry.file_type().is_ok_and(|kind| kind.is_file());
            if let Some(name) = entry.file_name().to_str() {
                entries.push((name.to_string(), plain));
            }
        }
        Ok(entries)
    }

    fn read(&self, file: &Path, max_bytes: usize) -> io::Result<Vec<u8>> {
        // Opening a named pipe waits for a writer, and a device never ends: only a plain file is
        // read.
        if !std::fs::metadata(file)?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let open = std::fs::File::open(file)?;
        let size = open.metadata().map_or(0, |meta| meta.len());
        let hint = usize::try_from(size).unwrap_or(0).min(max_bytes);
        let mut bytes = Vec::with_capacity(hint + 1);
        open.take(max_bytes as u64 + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}

/// How many more tries a file call gets when another program holds the file for a moment.
const HELD_OPEN_RETRIES: u32 = 3;
/// The pause before each of those tries. The worst case added to a call is 60 ms, and only when
/// the file stays held.
const HELD_OPEN_PAUSE: std::time::Duration = std::time::Duration::from_millis(20);

/// Runs `call`, and runs it again (at most [`HELD_OPEN_RETRIES`] times, after a pause) while it
/// fails because the file is held open for a moment. Any other error is returned at once.
pub(super) fn retry_while_held_open<T>(mut call: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut retries = 0;
    loop {
        match call() {
            Err(error) if retries < HELD_OPEN_RETRIES && is_held_open(&error) => {
                retries += 1;
                std::thread::sleep(HELD_OPEN_PAUSE);
            }
            result => return result,
        }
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
    // Another program (a virus scanner) can hold the target open for a moment.
    retry_while_held_open(|| fs.rename(&temp, &target)).inspect_err(|_| {
        let _ = fs.remove_file(&temp);
    })
}

/// Whether a failed rename or read may be a program holding the file open for a moment: access
/// denied, or on Windows a sharing violation (error 32), which `std` does not give its own kind.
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
    /// Another program held the file open for the whole of a few tries (access denied or a
    /// sharing violation): the file is most likely good. The store must not write over it.
    Busy(io::ErrorKind),
    /// The file could not be read (a folder in its place, no permission, a failing disk).
    Unreadable(io::ErrorKind),
}

/// Reads `file` in one go, at most [`MAX_FILE_BYTES`], trying again a few times when another
/// program holds it open for a moment (a replacing write on Windows can do that to a reader).
pub(super) fn read_file(fs: &dyn Fs, file: &Path) -> FileRead {
    match retry_while_held_open(|| fs.read(file, MAX_FILE_BYTES)) {
        Ok(bytes) if bytes.len() > MAX_FILE_BYTES => FileRead::TooLarge,
        Ok(bytes) => FileRead::Bytes(bytes),
        // A part of the path that is a file (or a missing folder) means there is no settings file.
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            FileRead::Missing
        }
        Err(error) if is_held_open(&error) => FileRead::Busy(error.kind()),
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
        /// A rename finds its source gone: another copy of the program moved it first.
        pub rename_source_gone: bool,
        /// How many renames fail with `PermissionDenied` before one may succeed.
        pub denied_renames: std::cell::Cell<u32>,
        pub fail_write: bool,
        /// Errors the next reads fail with, one each, before a read may succeed.
        pub read_failures: RefCell<std::collections::VecDeque<io::Error>>,
        /// Every read fails with this kind.
        pub read_always: Option<io::ErrorKind>,
        /// How many reads were asked for.
        pub reads: std::cell::Cell<u32>,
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
            if self.rename_source_gone {
                let _ = RealFs.remove_file(from);
                return Err(io::ErrorKind::NotFound.into());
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
        fn exists(&self, path: &Path) -> io::Result<bool> {
            self.calls.borrow_mut().push(("exists".into(), path.into()));
            RealFs.exists(path)
        }
        fn list(&self, folder: &Path) -> io::Result<Vec<(String, bool)>> {
            self.calls.borrow_mut().push(("list".into(), folder.into()));
            RealFs.list(folder)
        }
        fn read(&self, file: &Path, max_bytes: usize) -> io::Result<Vec<u8>> {
            self.reads.set(self.reads.get() + 1);
            if let Some(kind) = self.read_always {
                return Err(kind.into());
            }
            if let Some(error) = self.read_failures.borrow_mut().pop_front() {
                return Err(error);
            }
            RealFs.read(file, max_bytes)
        }
    }

    fn file_with(text: &[u8]) -> (TempDir, PathBuf) {
        let dir = TempDir::new("settings-read-retry");
        let file = dir.path().join("settings.txt");
        std::fs::write(&file, text).unwrap();
        (dir, file)
    }

    fn denied() -> io::Error {
        io::ErrorKind::PermissionDenied.into()
    }

    #[test]
    fn a_read_held_up_for_a_moment_is_tried_again() {
        for held in 1..=3 {
            let (_dir, file) = file_with(b"hello");
            let fs = Recording::default();
            fs.read_failures
                .borrow_mut()
                .extend((0..held).map(|_| denied()));
            assert!(matches!(read_file(&fs, &file), FileRead::Bytes(b) if b == b"hello"));
            assert_eq!(fs.reads.get(), held + 1);
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_sharing_violation_on_a_read_is_tried_again() {
        let (_dir, file) = file_with(b"hello");
        let fs = Recording::default();
        fs.read_failures
            .borrow_mut()
            .push_back(io::Error::from_raw_os_error(32));
        assert!(matches!(read_file(&fs, &file), FileRead::Bytes(b) if b == b"hello"));
        assert_eq!(fs.reads.get(), 2);
    }

    #[test]
    fn a_read_held_for_good_gives_up_after_a_few_tries_as_busy() {
        let (_dir, file) = file_with(b"hello");
        let fs = Recording {
            read_always: Some(io::ErrorKind::PermissionDenied),
            ..Recording::default()
        };
        let started = std::time::Instant::now();
        assert!(matches!(
            read_file(&fs, &file),
            FileRead::Busy(io::ErrorKind::PermissionDenied)
        ));
        assert_eq!(fs.reads.get(), 4, "one try and three more");
        assert!(started.elapsed() < std::time::Duration::from_millis(500));
    }

    #[test]
    fn a_missing_file_is_missing_at_once_without_a_pause() {
        let dir = TempDir::new("settings-read-missing");
        let fs = Recording::default();
        assert!(matches!(
            read_file(&fs, &dir.path().join("settings.txt")),
            FileRead::Missing
        ));
        assert_eq!(fs.reads.get(), 1, "no second try, so no pause");
    }

    #[test]
    fn a_file_in_place_of_a_folder_of_the_path_means_there_is_no_settings_file() {
        let dir = TempDir::new("settings-read-not-a-dir");
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        assert!(matches!(
            read_file(&RealFs, &blocker.join("inner").join("settings.txt")),
            FileRead::Missing
        ));
    }

    #[test]
    fn another_failure_is_unreadable_without_a_second_try() {
        let (_dir, file) = file_with(b"hello");
        let fs = Recording {
            read_always: Some(io::ErrorKind::Other),
            ..Recording::default()
        };
        assert!(matches!(
            read_file(&fs, &file),
            FileRead::Unreadable(io::ErrorKind::Other)
        ));
        assert_eq!(fs.reads.get(), 1);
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
                    // The product's read. On Windows it may meet a file that is being replaced
                    // for longer than its few tries while four writers never pause: `Busy` is
                    // then the right answer (the store keeps the file) and is not counted. A
                    // missing or unreadable file, or a torn one, is a failure.
                    match read_file(&RealFs, &folder.join("settings.txt")) {
                        FileRead::Bytes(bytes) => {
                            assert_eq!(bytes.len(), 4000, "a torn or empty file");
                            assert!(bytes.iter().all(|b| *b == bytes[0]), "a mixed file");
                            reads += 1;
                        }
                        FileRead::Busy(_) => {}
                        other => panic!("the file is always there and readable: {other:?}"),
                    }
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
        assert!(matches!(read_file(&RealFs, &file), FileRead::Missing));
        std::fs::write(&file, b"").unwrap();
        assert!(matches!(read_file(&RealFs, &file), FileRead::Bytes(b) if b.is_empty()));
        std::fs::write(&file, b"\xff\xfe not utf8").unwrap();
        assert!(matches!(read_file(&RealFs, &file), FileRead::Bytes(b) if b.len() == 11));
        std::fs::write(&file, vec![b'x'; MAX_FILE_BYTES]).unwrap();
        assert!(
            matches!(read_file(&RealFs, &file), FileRead::Bytes(b) if b.len() == MAX_FILE_BYTES)
        );
        std::fs::write(&file, vec![b'x'; MAX_FILE_BYTES + 1]).unwrap();
        assert!(matches!(read_file(&RealFs, &file), FileRead::TooLarge));
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(matches!(read_file(&RealFs, &file), FileRead::Unreadable(_)));
    }

    /// Only a plain file is read. A named pipe would hang the open until a writer comes and a
    /// device never ends; neither can be made here without starting a process (the test of
    /// `only_the_engine_starts_processes` forbids it), so two devices stand for them.
    #[cfg(unix)]
    #[test]
    fn a_device_in_place_of_the_file_is_not_read() {
        for device in ["/dev/null", "/dev/zero"] {
            assert!(
                matches!(
                    read_file(&RealFs, Path::new(device)),
                    FileRead::Unreadable(_)
                ),
                "{device}"
            );
        }
    }
}
