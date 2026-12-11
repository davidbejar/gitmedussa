//! The store: the settings in memory, where they live on the disk, and when they are written.
//!
//! The application keeps one [`SettingsStore`]. It reads the file once at start-up
//! ([`SettingsStore::open`], one small file read and one pass over its text), changes the
//! settings through [`SettingsStore::update`] (which marks them changed), and saves when it
//! decides to: after a pause (debounced) and when it quits.
//!
//! Saving is in two steps so that the disk work can run off the main thread:
//! [`SettingsStore::begin_save`] makes the text on the calling thread (a few microseconds) and
//! returns a [`PendingSave`], which is plain data and `Send`; [`PendingSave::write`] does the
//! disk work on any thread and returns a [`SaveDone`]; [`SettingsStore::finish_save`] takes it
//! back. [`SettingsStore::save`] does the three steps in a row on the calling thread (for the
//! quit, and for tests).
//!
//! A save writes nothing if nothing changed since the last write or read, or if the new text
//! equals the text last written or read. Several saves may be in flight: each carries the
//! revision of the settings it was made from, writes are one at a time, and a write that would
//! put an older text over a newer one is skipped. So the quit may call [`SettingsStore::save`]
//! while a debounced write is still running, and a [`PendingSave`] that is dropped without being
//! written blocks nothing.
//!
//! A file written by a newer program is never written over ([`SettingsStore::newer_version`]).
//!
//! Without a folder (the home folder could not be told, or a test asks for none) the store works
//! in memory only: everything works, nothing is written. [`Notice::NoFolder`] says so once.

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use super::file::{read_file, write_atomic, FileRead, Fs, RealFs};
use super::folder::{default_folder, resolve_folder, Platform, FILE_NAME};
use super::model::Settings;
use super::text::FORMAT_VERSION;
use std::ffi::OsString;

/// Something worth telling the person once. It never carries a path or file content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// No settings folder could be told: the settings live in memory only.
    NoFolder,
    /// The settings file exists but could not be read: the defaults are used. If another program
    /// held it open for the whole of a few tries, it is not written over for the whole run.
    Unreadable(io::ErrorKind),
    /// The settings file is too big to be ours: the defaults are used.
    TooLarge,
    /// The settings file is not a gitMedussa settings file: the defaults are used, and the first
    /// save replaces it.
    NotSettings,
    /// The file was written by a newer gitMedussa (this version number). It was read as far as
    /// understood, and it is never written over: a save does nothing for the whole run (see
    /// [`SettingsStore::newer_version`]).
    NewerVersion(u32),
    /// Some lines were damaged and skipped.
    Damaged {
        /// How many lines.
        lines: usize,
    },
}

/// What a save did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    /// The file was written.
    Written,
    /// Nothing needed writing.
    Unchanged,
    /// There is no folder: nothing was written, and nothing will be.
    MemoryOnly,
    /// The file was written by a newer gitMedussa and is kept as it is.
    Kept,
}

/// The work of one save, ready to run on any thread: the folder and the text to write.
#[derive(Debug)]
pub struct PendingSave {
    folder: PathBuf,
    text: String,
    revision: u64,
    written: Arc<Mutex<u64>>,
}

/// What a [`PendingSave`] did, to hand back to [`SettingsStore::finish_save`].
#[derive(Debug)]
pub struct SaveDone {
    text: String,
    revision: u64,
    result: io::Result<()>,
}

impl PendingSave {
    /// Writes the file (see the `file` module); blocks on the disk. Callable on any thread.
    pub fn write(self) -> SaveDone {
        self.write_with(&RealFs)
    }

    pub(super) fn write_with(self, fs: &dyn Fs) -> SaveDone {
        // One write at a time, and never an older text over a newer one, whatever order the
        // threads run in.
        let mut newest = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        let result = if self.revision < *newest {
            Ok(())
        } else {
            write_atomic(fs, &self.folder, FILE_NAME, self.text.as_bytes())
                .inspect(|()| *newest = self.revision)
        };
        drop(newest);
        SaveDone {
            text: self.text,
            revision: self.revision,
            result,
        }
    }
}

/// The settings, their place on the disk and what has been written.
#[derive(Debug)]
pub struct SettingsStore {
    folder: Option<PathBuf>,
    settings: Settings,
    /// The text last written or read, to tell a real change from none.
    last_text: Option<String>,
    /// Counts the changes marked; a save knows which one it carries.
    revision: u64,
    /// The revision the disk has (or was read at).
    saved_revision: u64,
    /// The newest revision any write of this store has put on the disk, shared with the pending
    /// saves, which run on other threads.
    written: Arc<Mutex<u64>>,
    notices: Vec<Notice>,
    /// The version of a file of a newer program, which is kept as it is.
    newer: Option<u32>,
    /// The file could not be opened at start-up because another program held it: it is kept as
    /// it is, like a file of a newer version.
    busy: bool,
}

impl SettingsStore {
    /// Opens the store on `folder` (`None` for memory only) and reads the settings file in it. A
    /// missing, empty, damaged or huge file gives the defaults; it never fails.
    pub fn open(folder: Option<PathBuf>) -> SettingsStore {
        SettingsStore::open_with(&RealFs, folder)
    }

    fn open_with(fs: &dyn Fs, folder: Option<PathBuf>) -> SettingsStore {
        let mut store = SettingsStore {
            folder,
            settings: Settings::new(),
            last_text: None,
            revision: 0,
            saved_revision: 0,
            written: Arc::new(Mutex::new(0)),
            notices: Vec::new(),
            newer: None,
            busy: false,
        };
        let Some(folder) = &store.folder else {
            store.notices.push(Notice::NoFolder);
            return store;
        };
        match read_file(fs, &folder.join(FILE_NAME)) {
            FileRead::Missing => {}
            FileRead::TooLarge => store.notices.push(Notice::TooLarge),
            FileRead::Busy(kind) => {
                // Most likely a good file that another program held for a moment: not ours to
                // replace with the defaults.
                store.busy = true;
                store.notices.push(Notice::Unreadable(kind));
            }
            FileRead::Unreadable(kind) => store.notices.push(Notice::Unreadable(kind)),
            FileRead::Bytes(bytes) if bytes.is_empty() => {}
            FileRead::Bytes(bytes) => {
                let parsed = Settings::parse(&bytes);
                match parsed.version {
                    None => store.notices.push(Notice::NotSettings),
                    Some(version) => {
                        if version > FORMAT_VERSION {
                            store.newer = Some(version);
                            store.notices.push(Notice::NewerVersion(version));
                        }
                        if parsed.malformed_lines > 0 {
                            store.notices.push(Notice::Damaged {
                                lines: parsed.malformed_lines,
                            });
                        }
                        store.settings = parsed.settings;
                        store.last_text = String::from_utf8(bytes).ok();
                    }
                }
            }
        }
        store
    }

    /// [`open`](SettingsStore::open) on the folder of this system and the real environment (or
    /// the folder `GITMEDUSSA_SETTINGS_DIR` names).
    pub fn open_default() -> SettingsStore {
        SettingsStore::open(default_folder())
    }

    /// [`open`](SettingsStore::open) on the folder `resolve_folder` gives for `platform` and the
    /// lookup `var`.
    pub fn open_with_env(
        platform: Platform,
        var: impl Fn(&str) -> Option<OsString>,
    ) -> SettingsStore {
        SettingsStore::open(resolve_folder(platform, var))
    }

    /// The format version of the file read at start-up when it is newer than this program
    /// knows; `None` otherwise.
    ///
    /// Such a file is read as far as it is understood and the settings work in memory, but
    /// nothing is written for the whole run, so an older program never destroys what a newer
    /// one saved.
    pub fn newer_version(&self) -> Option<u32> {
        self.newer
    }

    /// The settings now.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes the settings with `change` and marks them changed.
    pub fn update<R>(&mut self, change: impl FnOnce(&mut Settings) -> R) -> R {
        self.revision += 1;
        change(&mut self.settings)
    }

    /// Marks the settings changed (after a change made some other way).
    pub fn mark_changed(&mut self) {
        self.revision += 1;
    }

    /// Whether something changed since the last write or read.
    pub fn is_changed(&self) -> bool {
        self.revision != self.saved_revision
    }

    /// The folder the file is in; `None` in memory-only mode.
    pub fn folder(&self) -> Option<&std::path::Path> {
        self.folder.as_deref()
    }

    /// The things worth telling the person; each is returned once.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    /// Step one of a save: the work to write the file, or `None` if there is nothing to write
    /// (memory only, nothing changed, the text equals what the disk has, another save is in
    /// flight, or the file was written by a newer version, which is never written over).
    pub fn begin_save(&mut self) -> Option<PendingSave> {
        let folder = self.folder.clone()?;
        if self.newer.is_some() || self.busy || !self.is_changed() {
            return None;
        }
        let text = self.settings.to_text();
        if self.last_text.as_deref() == Some(text.as_str()) {
            self.saved_revision = self.revision;
            return None;
        }
        Some(PendingSave {
            folder,
            text,
            revision: self.revision,
            written: Arc::clone(&self.written),
        })
    }

    /// Step three of a save: takes back what [`PendingSave::write`] did. A failure leaves the
    /// changes marked, so the next save tries again.
    pub fn finish_save(&mut self, done: SaveDone) -> io::Result<()> {
        done.result?;
        // A save that finishes late must not undo what a newer one recorded.
        if done.revision >= self.saved_revision {
            self.last_text = Some(done.text);
            self.saved_revision = done.revision;
        }
        Ok(())
    }

    /// All three steps on this thread.
    pub fn save(&mut self) -> io::Result<SaveOutcome> {
        if self.folder.is_none() {
            return Ok(SaveOutcome::MemoryOnly);
        }
        if self.newer.is_some() || self.busy {
            return Ok(SaveOutcome::Kept);
        }
        match self.begin_save() {
            None => Ok(SaveOutcome::Unchanged),
            Some(pending) => {
                let done = pending.write();
                self.finish_save(done)?;
                Ok(SaveOutcome::Written)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::file::tests::Recording;
    use super::super::model::*;
    use super::super::tabs::lexical_id;
    use super::*;
    use crate::test_support::TempDir;
    use std::path::Path;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("~/code/{name}"))
    }

    fn id(path: &Path) -> PathBuf {
        lexical_id(path)
    }

    fn file(dir: &TempDir) -> PathBuf {
        dir.path().join(FILE_NAME)
    }

    fn assert_send<T: Send>() {}

    #[test]
    fn the_store_and_the_pending_save_can_cross_threads() {
        assert_send::<SettingsStore>();
        assert_send::<PendingSave>();
        assert_send::<SaveDone>();
    }

    #[test]
    fn without_a_folder_it_works_in_memory_and_says_so_once() {
        let mut store = SettingsStore::open(None);
        assert_eq!(store.take_notices(), [Notice::NoFolder]);
        assert!(store.take_notices().is_empty());
        assert!(store.folder().is_none());
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        assert!(store.is_changed());
        assert_eq!(store.save().unwrap(), SaveOutcome::MemoryOnly);
        assert!(store.begin_save().is_none());
        assert_eq!(store.settings().tabs.tabs(), [p("a")]);
    }

    #[test]
    fn a_folder_that_cannot_be_told_gives_a_memory_only_store() {
        let store = SettingsStore::open_with_env(Platform::MacOs, |_| None);
        assert!(store.folder().is_none());
        let mut store = store;
        assert_eq!(store.take_notices(), [Notice::NoFolder]);
    }

    #[test]
    fn the_override_variable_names_the_folder() {
        let dir = TempDir::new("settings-override");
        let want: OsString = dir.path().into();
        let store = SettingsStore::open_with_env(Platform::MacOs, |name| {
            (name == super::super::folder::OVERRIDE_VAR).then(|| want.clone())
        });
        assert_eq!(store.folder(), Some(dir.path()));
    }

    #[test]
    fn a_missing_file_gives_the_defaults_without_a_notice_and_without_writing() {
        let dir = TempDir::new("settings-missing");
        let folder = dir.path().join("not-yet");
        let mut store = SettingsStore::open(Some(folder.clone()));
        assert!(store.take_notices().is_empty());
        assert_eq!(store.settings(), &Settings::new());
        assert!(!store.is_changed());
        assert_eq!(store.save().unwrap(), SaveOutcome::Unchanged);
        assert!(!folder.exists(), "reading and an idle save create nothing");
    }

    #[test]
    fn a_change_is_written_and_read_back_by_the_next_start() {
        let dir = TempDir::new("settings-roundtrip");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            s.tabs.open(p("a"), id);
            s.tabs.open(p("b"), id);
            s.view.diff.mode = DiffModeSetting::Inline;
            s.view.panels.left_width = Some(300.);
        });
        assert_eq!(store.save().unwrap(), SaveOutcome::Written);
        assert!(!store.is_changed());
        let again = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(again.settings(), store.settings());
        assert!(!again.is_changed());
    }

    #[test]
    fn saving_when_nothing_changed_writes_nothing() {
        let dir = TempDir::new("settings-idle");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        assert_eq!(store.save().unwrap(), SaveOutcome::Written);
        std::fs::remove_file(file(&dir)).unwrap();
        assert_eq!(store.save().unwrap(), SaveOutcome::Unchanged);
        assert!(!file(&dir).exists(), "an unchanged store does not write");
        store.mark_changed();
        assert_eq!(
            store.save().unwrap(),
            SaveOutcome::Unchanged,
            "marked, but the text is what was last written"
        );
        assert!(!file(&dir).exists());
        assert!(!store.is_changed());
    }

    #[test]
    fn an_untouched_file_is_not_rewritten_at_the_start_or_at_the_quit() {
        let dir = TempDir::new("settings-untouched");
        let mut first = SettingsStore::open(Some(dir.path().to_path_buf()));
        first.update(|s| {
            s.tabs.open(p("a"), id);
        });
        first.save().unwrap();
        std::fs::remove_file(file(&dir)).unwrap();
        std::fs::write(file(&dir), first.settings().to_text()).unwrap();
        let before = std::fs::metadata(file(&dir)).unwrap().modified().unwrap();
        let mut second = SettingsStore::open(Some(dir.path().to_path_buf()));
        second.mark_changed();
        assert_eq!(second.save().unwrap(), SaveOutcome::Unchanged);
        let after = std::fs::metadata(file(&dir)).unwrap().modified().unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn the_disk_work_can_run_on_another_thread() {
        let dir = TempDir::new("settings-thread");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        let pending = store.begin_save().expect("something to write");
        let done = std::thread::spawn(move || pending.write()).join().unwrap();
        store.finish_save(done).unwrap();
        assert!(!store.is_changed());
        assert!(file(&dir).exists());
        assert!(store.begin_save().is_none());
    }

    #[test]
    fn quitting_while_a_save_is_in_flight_still_saves_the_last_change() {
        let dir = TempDir::new("settings-quit");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        let in_flight = store.begin_save().unwrap();
        store.update(|s| {
            s.tabs.open(p("b"), id);
        });
        assert_eq!(
            store.save().unwrap(),
            SaveOutcome::Written,
            "the quit writes it"
        );
        let read = |dir: &TempDir| {
            SettingsStore::open(Some(dir.path().to_path_buf()))
                .settings()
                .tabs
                .tabs()
                .to_vec()
        };
        assert_eq!(read(&dir), [p("a"), p("b")]);
        // The older write, finishing late, must not put the older text back.
        let late = in_flight.write();
        store.finish_save(late).unwrap();
        assert_eq!(read(&dir), [p("a"), p("b")]);
        assert!(!store.is_changed());
    }

    #[test]
    fn a_pending_save_that_is_dropped_blocks_nothing() {
        let dir = TempDir::new("settings-dropped");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        drop(store.begin_save().unwrap());
        assert!(store.is_changed());
        assert_eq!(store.save().unwrap(), SaveOutcome::Written);
    }

    #[test]
    fn two_saves_in_flight_finish_in_any_order() {
        let dir = TempDir::new("settings-two-inflight");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        let first = store.begin_save().unwrap();
        store.update(|s| {
            s.tabs.open(p("b"), id);
        });
        let second = store.begin_save().expect("a newer save may start");
        let (second_done, first_done) = (second.write(), first.write());
        store.finish_save(second_done).unwrap();
        store.finish_save(first_done).unwrap();
        assert!(!store.is_changed());
        let again = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(again.settings().tabs.tabs(), [p("a"), p("b")]);
    }

    #[test]
    fn a_change_made_while_a_save_is_in_flight_stays_marked() {
        let dir = TempDir::new("settings-inflight");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        let pending = store.begin_save().unwrap();
        store.update(|s| {
            s.tabs.open(p("b"), id);
        });
        let done = pending.write();
        store.finish_save(done).unwrap();
        assert!(store.is_changed());
        assert_eq!(store.save().unwrap(), SaveOutcome::Written);
        let again = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(again.settings().tabs.tabs(), [p("a"), p("b")]);
    }

    #[test]
    fn a_failed_write_keeps_the_changes_marked_and_the_old_file() {
        let dir = TempDir::new("settings-failed");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        store.save().unwrap();
        store.update(|s| {
            s.tabs.open(p("b"), id);
        });
        let pending = store.begin_save().unwrap();
        let fs = Recording {
            fail_rename: true,
            ..Recording::default()
        };
        let done = pending.write_with(&fs);
        assert!(store.finish_save(done).is_err());
        assert!(store.is_changed());
        assert_eq!(
            SettingsStore::open(Some(dir.path().to_path_buf()))
                .settings()
                .tabs
                .tabs(),
            [p("a")]
        );
        assert_eq!(
            store.save().unwrap(),
            SaveOutcome::Written,
            "the next save tries again"
        );
    }

    #[test]
    fn an_empty_garbage_or_foreign_file_gives_the_defaults() {
        for (bytes, notices) in [
            (&b""[..], vec![]),
            (
                b"\x00\x01\x02\xff\xfe garbage \x80",
                vec![Notice::NotSettings],
            ),
            (b"{\"json\": 1}", vec![Notice::NotSettings]),
            (b"gitmedussa-settings", vec![Notice::NotSettings]),
        ] {
            let dir = TempDir::new("settings-garbage");
            std::fs::write(file(&dir), bytes).unwrap();
            let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
            assert_eq!(store.settings(), &Settings::new(), "{bytes:?}");
            assert_eq!(store.take_notices(), notices, "{bytes:?}");
            store.update(|s| {
                s.tabs.open(p("a"), id);
            });
            assert_eq!(
                store.save().unwrap(),
                SaveOutcome::Written,
                "the app can save over it"
            );
            assert_eq!(
                SettingsStore::open(Some(dir.path().to_path_buf()))
                    .settings()
                    .tabs
                    .tabs(),
                [p("a")]
            );
        }
    }

    #[test]
    fn a_folder_in_place_of_the_file_is_survived() {
        let dir = TempDir::new("settings-dir-file");
        std::fs::create_dir(file(&dir)).unwrap();
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(store.settings(), &Settings::new());
        assert!(matches!(store.take_notices()[..], [Notice::Unreadable(_)]));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        assert!(store.save().is_err());
        assert!(store.is_changed());
        assert!(file(&dir).is_dir());
    }

    #[test]
    fn a_file_held_open_at_launch_is_never_written_over() {
        let dir = TempDir::new("settings-held");
        let text = "gitmedussa-settings 1\ntab = ~/code/keep\n";
        std::fs::write(file(&dir), text).unwrap();
        let fs = Recording {
            read_always: Some(io::ErrorKind::PermissionDenied),
            ..Recording::default()
        };
        let mut store = SettingsStore::open_with(&fs, Some(dir.path().to_path_buf()));
        assert!(matches!(store.take_notices()[..], [Notice::Unreadable(_)]));
        store.update(|s| {
            s.tabs.open(p("a"), id);
        });
        assert!(store.begin_save().is_none());
        assert_eq!(store.save().unwrap(), SaveOutcome::Kept);
        assert_eq!(std::fs::read_to_string(file(&dir)).unwrap(), text);
    }

    #[test]
    fn a_huge_file_is_ignored() {
        let dir = TempDir::new("settings-huge");
        let mut bytes = b"gitmedussa-settings 1\ntab = ~/code/a\n".to_vec();
        bytes.resize(super::super::text::MAX_FILE_BYTES + 1, b'#');
        std::fs::write(file(&dir), bytes).unwrap();
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(store.settings(), &Settings::new());
        assert_eq!(store.take_notices(), [Notice::TooLarge]);
    }

    #[test]
    fn a_newer_file_is_read_as_far_as_understood_and_a_damaged_one_is_reported() {
        let dir = TempDir::new("settings-newer");
        std::fs::write(
            file(&dir),
            "gitmedussa-settings 9\ntab = ~/code/a\nnew = 1\nbroken line\n",
        )
        .unwrap();
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(store.settings().tabs.tabs(), [p("a")]);
        assert_eq!(
            store.take_notices(),
            [Notice::NewerVersion(9), Notice::Damaged { lines: 1 }]
        );
    }

    #[test]
    fn a_file_of_a_newer_version_is_never_written_over() {
        let dir = TempDir::new("settings-newer-keep");
        let original = "gitmedussa-settings 9\ntab = ~/code/a\nfuture = 1\n";
        std::fs::write(file(&dir), original).unwrap();
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(store.newer_version(), Some(9));
        store.update(|s| {
            s.tabs.open(p("b"), id);
        });
        assert!(store.begin_save().is_none(), "no pending write is made");
        assert_eq!(store.save().unwrap(), SaveOutcome::Kept);
        assert_eq!(std::fs::read_to_string(file(&dir)).unwrap(), original);
        // The settings still work in memory for the rest of the run.
        assert_eq!(store.settings().tabs.tabs(), [p("a"), p("b")]);
    }

    #[test]
    fn a_file_of_this_version_or_a_damaged_one_is_not_protected() {
        let dir = TempDir::new("settings-not-newer");
        std::fs::write(
            file(&dir),
            "gitmedussa-settings 1\ntab = ~/code/a\nbroken\n",
        )
        .unwrap();
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(store.newer_version(), None);
        store.update(|s| {
            s.tabs.open(p("b"), id);
        });
        assert_eq!(store.save().unwrap(), SaveOutcome::Written);
        std::fs::write(file(&dir), "not a settings file at all\n").unwrap();
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(store.newer_version(), None);
        store.update(|s| {
            s.tabs.open(p("c"), id);
        });
        assert_eq!(store.save().unwrap(), SaveOutcome::Written);
    }

    /// The names in the settings folder that start like a backup of the file.
    fn backups(dir: &TempDir) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with("settings.txt.unreadable-"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_that_is_not_ours_is_kept_aside_before_the_defaults_are_saved() {
        let cases: [(&str, Vec<u8>); 4] = [
            ("not text", b"\x00\x01\x02\xff\xfe garbage \x80".to_vec()),
            ("json", b"{\"json\": 1}".to_vec()),
            ("no version", b"gitmedussa-settings".to_vec()),
            (
                "too big",
                [
                    b"gitmedussa-settings 1\n".to_vec(),
                    vec![b'#'; super::super::text::MAX_FILE_BYTES],
                ]
                .concat(),
            ),
        ];
        for (what, bytes) in cases {
            let dir = TempDir::new("settings-keep-aside");
            std::fs::write(file(&dir), &bytes).unwrap();
            let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
            assert_eq!(store.settings(), &Settings::new(), "{what}");
            let kept = backups(&dir);
            assert_eq!(kept.len(), 1, "{what}: {kept:?}");
            assert_eq!(
                std::fs::read(dir.path().join(&kept[0])).unwrap(),
                bytes,
                "{what}: the backup is the file as it was"
            );
            assert!(
                !file(&dir).exists(),
                "{what}: the file was moved, not copied"
            );
            store.update(|s| {
                s.tabs.open(p("a"), id);
            });
            assert_eq!(store.save().unwrap(), SaveOutcome::Written, "{what}");
            assert_eq!(backups(&dir), kept, "{what}: the backup is not touched");
        }
    }

    #[test]
    fn a_file_that_can_be_read_is_never_moved() {
        let healthy = "gitmedussa-settings 1\ntab = ~/code/a\n";
        let cases = [
            ("healthy", healthy.to_string()),
            ("empty", String::new()),
            (
                "unknown keys of a newer program",
                format!("{healthy}future.key = 1\n[future]\nx = 2\n"),
            ),
            (
                "a newer version",
                "gitmedussa-settings 9\ntab = ~/code/a\n".to_string(),
            ),
            ("some lines damaged", format!("{healthy}broken line\n")),
        ];
        for (what, text) in cases {
            let dir = TempDir::new("settings-never-moved");
            std::fs::write(file(&dir), &text).unwrap();
            let _store = SettingsStore::open(Some(dir.path().to_path_buf()));
            assert!(backups(&dir).is_empty(), "{what}");
            assert_eq!(std::fs::read_to_string(file(&dir)).unwrap(), text, "{what}");
        }
    }

    #[test]
    fn the_next_start_after_a_backup_finds_a_good_file_and_makes_no_second_backup() {
        let dir = TempDir::new("settings-second-start");
        std::fs::write(file(&dir), b"\xff\xfe not settings").unwrap();
        let mut first = SettingsStore::open(Some(dir.path().to_path_buf()));
        first.update(|s| {
            s.tabs.open(p("a"), id);
        });
        first.save().unwrap();
        let kept = backups(&dir);
        assert_eq!(kept.len(), 1);
        let mut second = SettingsStore::open(Some(dir.path().to_path_buf()));
        assert_eq!(second.settings().tabs.tabs(), [p("a")]);
        assert!(second.take_notices().is_empty());
        assert_eq!(backups(&dir), kept);
    }

    #[test]
    fn two_programs_saving_in_turn_never_leave_a_torn_file() {
        let dir = TempDir::new("settings-two");
        let mut a = SettingsStore::open(Some(dir.path().to_path_buf()));
        let mut b = SettingsStore::open(Some(dir.path().to_path_buf()));
        for n in 0..30 {
            a.update(|s| {
                s.tabs.open(p(&format!("a{n}")), id);
            });
            b.update(|s| {
                s.view.panels.left_width = Some(200. + n as f32);
            });
            let (first, second) = if n % 2 == 0 {
                (&mut a, &mut b)
            } else {
                (&mut b, &mut a)
            };
            first.save().unwrap();
            second.save().unwrap();
            let parsed = Settings::parse(&std::fs::read(file(&dir)).unwrap());
            assert_eq!(parsed.version, Some(1));
            assert_eq!((parsed.malformed_lines, parsed.unknown_lines), (0, 0));
        }
    }

    #[test]
    fn opening_a_real_file_is_quick() {
        let dir = TempDir::new("settings-open-cost");
        let mut store = SettingsStore::open(Some(dir.path().to_path_buf()));
        store.update(|s| {
            for n in 0..10 {
                s.tabs.open(p(&format!("tab{n}")), id);
                s.set_folds(
                    &p(&format!("tab{n}")),
                    vec![(crate::panel::FoldKey::Remote("origin".into()), false)],
                    id,
                );
            }
        });
        store.save().unwrap();
        let start = std::time::Instant::now();
        let runs = 200;
        for _ in 0..runs {
            std::hint::black_box(SettingsStore::open(Some(dir.path().to_path_buf())));
        }
        let each = start.elapsed() / runs;
        eprintln!("SettingsStore::open of a real file: {each:?} (this build)");
        assert!(each < std::time::Duration::from_millis(100), "{each:?}");
    }

    #[test]
    fn a_save_never_writes_outside_the_settings_folder() {
        let dir = TempDir::new("settings-outside");
        let folder = dir.path().join("gitMedussa");
        let mut store = SettingsStore::open(Some(folder.clone()));
        store.update(|s| {
            for hostile in [
                "../../outside",
                "/etc/passwd",
                "..",
                ".",
                "a/../../b",
                "~/code/x",
            ] {
                s.tabs.open(PathBuf::from(hostile), id);
            }
            s.set_folds(
                Path::new("../../outside"),
                vec![(crate::panel::FoldKey::Remote("../../x".into()), true)],
                id,
            );
        });
        let fs = Recording::default();
        let done = store.begin_save().unwrap().write_with(&fs);
        store.finish_save(done).unwrap();
        let calls = fs.calls.borrow();
        assert!(!calls.is_empty());
        for (kind, path) in calls.iter() {
            assert!(path.starts_with(&folder), "{kind} {path:?}");
        }
        let all: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(all.len(), 1, "nothing next to the folder");
    }
}
