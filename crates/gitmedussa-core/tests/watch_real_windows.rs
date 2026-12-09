//! The file watcher on real Windows folders: cases only Windows has, and the Windows versions of
//! cases that `watch_real.rs` runs on macOS.
//!
//! The Windows side of the watcher was written and first run on the CI runners; this file is how
//! it is tested there. It follows the rules of `watch_real.rs` (see `support/watching.rs`): every
//! wait polls with a generous timeout, a probe file proves a watch live, and a rescan is never
//! accepted as proof of a class.
//!
//! What the CI runners offered when these tests were written (windows-latest, x64, and
//! windows-11-arm, ARM64; both alike): the account is an administrator; the system drive holds the
//! temporary folder and the checkout is on a second NTFS drive; 8.3 short names are enabled on
//! the system drive (the temporary folder is itself reached through a short user folder name);
//! `subst` works; `net use X: \\localhost\c$` maps a network drive that `GetDriveTypeW` reports as
//! remote, and `\\localhost\c$\` is reachable; directory symbolic links can be created; a ReFS
//! volume (or a Dev Drive) can be made in about three seconds with `diskpart` on a virtual disk;
//! WSL is installed without any distribution, so there is no WSL share. Git 2.56, four cores.
//!
//! Machine-wide things (drive letters, virtual disks) are made only when the environment
//! variable `GITMEDUSSA_TEST_MACHINE_WIDE` is set to something: the Windows jobs of
//! `.github/workflows/ci.yml` set it. The tests that need them skip with a message otherwise, so
//! a developer's machine is not changed by a plain `cargo test`, whatever else is in their
//! environment. When it is set and a drive or volume cannot be made, the test fails with a
//! message: it never passes without testing.
//!
//! Each test that can only fail on Windows names, in its comment, the one-line change to the
//! watcher that makes it fail.
#![cfg(windows)]
mod support;
#[path = "support/watching.rs"]
mod watching;

use std::ffi::OsStr;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gitmedussa_core::{CannotWatch, Changes, WatchRoots, WatchSignal, Watcher};
use support::*;
use watching::*;

// ---------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------

/// Drive letters, mapped drives and virtual disks are machine-wide: tests that make them run one
/// at a time.
static MACHINE: Mutex<()> = Mutex::new(());

fn machine_wide_set() -> bool {
    std::env::var("GITMEDUSSA_TEST_MACHINE_WIDE").is_ok_and(|v| !v.is_empty())
}

/// When the machine-wide switch is set, a test that cannot set up what it needs must fail, not
/// pass without testing anything. Without the switch it skips, as it always did.
fn skip_or_fail_when_machine_wide(why: &str) {
    if machine_wide_set() {
        panic!("GITMEDUSSA_TEST_MACHINE_WIDE is set, but the test cannot be set up: {why}");
    }
    eprintln!("skipped: {why}");
}

fn machine_wide_allowed(what: &str) -> bool {
    let allowed = machine_wide_set();
    if !allowed {
        eprintln!(
            "skipped: {what} changes the machine; set GITMEDUSSA_TEST_MACHINE_WIDE to run it"
        );
    }
    allowed
}

/// A drive letter nothing uses, counting down from Z.
fn free_letter() -> char {
    ('D'..='Z')
        .rev()
        .find(|c| !Path::new(&format!("{c}:\\")).exists())
        .expect("a free drive letter")
}

/// Runs a program and returns whether it succeeded, with what it printed.
fn run(program: &str, args: &[&OsStr]) -> (bool, String) {
    let out = Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap_or_else(|e| panic!("run {program}: {e}"));
    let mut text = format!("exit {:?}\n", out.status.code());
    text.push_str(&String::from_utf8_lossy(&out.stdout));
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

/// The 8.3 name of `path`, which must exist; `None` when the volume gives it none.
fn short_path(path: &Path) -> Option<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut out = vec![0u16; 1024];
    // SAFETY: a NUL-terminated path and a buffer whose length is passed.
    let n = unsafe { GetShortPathNameW(wide.as_ptr(), out.as_mut_ptr(), out.len() as u32) };
    if n == 0 || n as usize >= out.len() {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(
        &out[..n as usize],
    )))
}

/// The file index the product compares (`nFileIndex`, 64 bits) and the 128-bit file id of the
/// folder at `path`, with the volume serial number.
fn folder_ids(path: &Path) -> Option<(u32, u64, [u8; 16])> {
    use windows_sys::Win32::Storage::FileSystem::{
        FileIdInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_INFO, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let folder = std::fs::OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .ok()?;
    let handle = folder.as_raw_handle();
    // SAFETY: both structures hold only integers, so all zeros is a valid value.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: an open handle and a buffer of the right type.
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
        return None;
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    // SAFETY: as above.
    let mut id: FILE_ID_INFO = unsafe { std::mem::zeroed() };
    // SAFETY: an open handle, the class that matches the buffer, and its size.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            (&mut id as *mut FILE_ID_INFO).cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    };
    if ok == 0 {
        return None;
    }
    Some((info.dwVolumeSerialNumber, index, id.FileId.Identifier))
}

fn describe(path: &Path) -> String {
    match folder_ids(path) {
        Some((volume, index, id)) => {
            let id: String = id.iter().rev().map(|b| format!("{b:02x}")).collect();
            format!("volume {volume:08x}, 64-bit index {index:016x}, 128-bit id {id}")
        }
        None => "unreadable".into(),
    }
}

/// Waits until the watcher has heard an event beyond `heard`.
fn wait_heard(w: &Watched, heard: u64) {
    let end = Instant::now() + TIMEOUT;
    while w.watcher.events_heard() <= heard {
        assert!(Instant::now() < end, "the change was never heard");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A virtual disk with a volume on it, made with `diskpart` and removed when dropped. Needs an
/// administrator; `None` (with a message) where it cannot be made.
struct Volume {
    letter: char,
    disk: PathBuf,
    _folder: TempDir,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl Volume {
    /// `file_system` is `refs` or `ntfs`.
    fn new(file_system: &str) -> Option<Volume> {
        if !machine_wide_allowed("a virtual disk") {
            return None;
        }
        let lock = MACHINE.lock().unwrap_or_else(|e| e.into_inner());
        let folder = TempDir::new("watch-volume");
        let disk = folder.path().join("disk.vhdx");
        let letter = free_letter();
        let script = folder.path().join("make.txt");
        std::fs::write(
            &script,
            format!(
                "create vdisk file=\"{}\" maximum=2048 type=expandable\nselect vdisk file=\"{}\"\n\
                 attach vdisk\ncreate partition primary\nformat fs={file_system} quick\n\
                 assign letter={letter}\n",
                disk.display(),
                disk.display()
            ),
        )
        .unwrap();
        let log = folder.path().join("make.log");
        let text = diskpart(&script, &log);
        eprintln!("FACT diskpart: {text}");
        // The volume can show up a moment after diskpart returns.
        let end = Instant::now() + Duration::from_secs(20);
        while !Path::new(&format!("{letter}:\\")).exists() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(200));
        }
        let volume = Volume {
            letter,
            disk,
            _folder: folder,
            _lock: lock,
        };
        if !Path::new(&format!("{letter}:\\")).exists() {
            skip_or_fail_when_machine_wide(&format!(
                "no {file_system} volume could be made: {text}"
            ));
            return None; // dropping detaches whatever was attached
        }
        Some(volume)
    }

    fn root(&self) -> PathBuf {
        PathBuf::from(format!("{}:\\", self.letter))
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
        let script = self.disk.with_file_name("remove.txt");
        let _ = std::fs::write(
            &script,
            format!(
                "select vdisk file=\"{}\"\ndetach vdisk\n",
                self.disk.display()
            ),
        );
        let _ = diskpart(&script, &self.disk.with_file_name("remove.log"));
    }
}

/// Runs a `diskpart` script. Its output only reaches a file, so it is redirected to `log`.
fn diskpart(script: &Path, log: &Path) -> String {
    use std::os::windows::process::CommandExt;
    let status = Command::new("cmd")
        .arg("/c")
        .raw_arg(format!(
            "diskpart /s \"{}\" > \"{}\" 2>&1",
            script.display(),
            log.display()
        ))
        .status();
    let text = std::fs::read_to_string(log).unwrap_or_default();
    format!("{status:?}\n{text}")
}

/// A drive letter made with `subst` or `net use`, removed when dropped.
struct DriveLetter {
    letter: char,
    network: bool,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl DriveLetter {
    fn subst(target: &Path) -> Option<DriveLetter> {
        if !machine_wide_allowed("subst") {
            return None;
        }
        let lock = MACHINE.lock().unwrap_or_else(|e| e.into_inner());
        let letter = free_letter();
        let (ok, text) = run(
            "subst",
            &[format!("{letter}:").as_ref(), target.as_os_str()],
        );
        if !ok {
            skip_or_fail_when_machine_wide(&format!("subst failed: {text}"));
            return None;
        }
        Some(DriveLetter {
            letter,
            network: false,
            _lock: lock,
        })
    }

    fn network(share: &str) -> Option<DriveLetter> {
        if !machine_wide_allowed("a mapped network drive") {
            return None;
        }
        let lock = MACHINE.lock().unwrap_or_else(|e| e.into_inner());
        let letter = free_letter();
        let (ok, text) = run(
            "net",
            &[
                "use".as_ref(),
                format!("{letter}:").as_ref(),
                share.as_ref(),
            ],
        );
        if !ok || !Path::new(&format!("{letter}:\\")).exists() {
            // Clean up first: a panic below must not leave the drive letter mapped.
            let _ = run(
                "net",
                &[
                    "use".as_ref(),
                    format!("{letter}:").as_ref(),
                    "/delete".as_ref(),
                    "/y".as_ref(),
                ],
            );
            skip_or_fail_when_machine_wide(&format!("net use failed: {text}"));
            return None;
        }
        Some(DriveLetter {
            letter,
            network: true,
            _lock: lock,
        })
    }
}

impl Drop for DriveLetter {
    fn drop(&mut self) {
        let drive = format!("{}:", self.letter);
        if self.network {
            let _ = run(
                "net",
                &[
                    "use".as_ref(),
                    drive.as_ref(),
                    "/delete".as_ref(),
                    "/y".as_ref(),
                ],
            );
        } else {
            let _ = run("subst", &[drive.as_ref(), "/d".as_ref()]);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Item 1: the watched folder deleted or renamed
// ---------------------------------------------------------------------------------------------

/// Deleting the watched folder ends the watch: its pending read fails with `ERROR_ACCESS_DENIED`
/// (5), and the sink gets a `Lost` as its last signal. Only changes may come before it (the
/// deletion of the files inside, if the quiet window ended in between), and nothing follows. The
/// macOS behaviour (a rescan, and the same path watched again once it exists) does not apply: a
/// new folder at the path is not watched. `still_valid` says so.
///
/// Shown to fail (CI, both runners): in `read_one` (`windows.rs`),
/// `hub.lose(CannotWatch::Internal)` in place of `ReadFailed(code)`.
#[test]
fn deleting_the_watched_folder_loses_the_watch() {
    let dir = TempDir::new("watch-win-delete");
    let root = repo(&dir);
    let w = watch(&root);
    std::fs::remove_dir_all(&root).expect("a watched folder can be deleted");
    // Waits for the `Lost` itself, up to the time-out: a stalled runner may be slow to send it.
    let signals = w.until_lost();
    assert!(
        matches!(
            signals.last(),
            Some(WatchSignal::Lost(CannotWatch::ReadFailed(5)))
        ),
        "{signals:?}"
    );
    assert!(
        signals[..signals.len() - 1]
            .iter()
            .all(|s| matches!(s, WatchSignal::Changed(_))),
        "{signals:?}"
    );
    assert!(!w.watcher.still_valid());
    // A folder made again at the same path is not watched: the signal said so.
    let end = Instant::now() + TIMEOUT;
    while std::fs::create_dir_all(&root).is_err() {
        // The deleted folder can stay "delete pending" for a moment.
        assert!(Instant::now() < end, "the folder could not be made again");
        std::thread::sleep(Duration::from_millis(50));
    }
    std::fs::write(root.join("new.txt"), "n\n").unwrap();
    assert!(w.collect_raw(SETTLE, Duration::from_secs(5)).is_empty());
}

/// Renaming the watched folder is not reported at all on Windows (on macOS it is a rescan): the
/// handle follows the folder to its new name, the read keeps running, and nothing tells the
/// sink. Changes inside the moved folder are still heard, classified by the names inside it.
/// Only `still_valid` knows that the path no longer leads there, so the owner must call it on
/// each window activation, as the module documentation says.
///
/// Mutation that makes it fail (stated, not shown): in `read_one` (`windows.rs`), report a
/// rescan for every completed read, `(Changes::RESCAN, 1)` in place of the walked records.
#[test]
fn renaming_the_watched_folder_is_silent_but_not_valid() {
    let dir = TempDir::new("watch-win-rename");
    let root = repo(&dir);
    let w = watch(&root);
    let moved = dir.path().join("moved");
    std::fs::rename(&root, &moved).expect("a watched folder can be renamed");
    let signals = w.collect_raw(SETTLE, Duration::from_secs(10));
    eprintln!("FACT rename: signals after the rename = {signals:?}");
    assert!(signals.is_empty(), "{signals:?}");
    assert!(!w.watcher.still_valid());
    // The watch still hears the moved folder.
    // Polls up to the time-out, writing again now and then.
    let mut n = 0;
    let mut last = Instant::now() - Duration::from_secs(1);
    let seen = w.until_class(Changes::WORK_FILES, || {
        if last.elapsed() >= Duration::from_millis(500) {
            n += 1;
            std::fs::write(moved.join("a.txt"), format!("edited {n}\n")).unwrap();
            last = Instant::now();
        }
    });
    eprintln!("FACT rename: classes for a change in the moved folder = {seen:?}");
    assert!(seen.contains(Changes::WORK_FILES), "{seen:?}");
}

// ---------------------------------------------------------------------------------------------
// Item 2: still_valid on NTFS and ReFS
// ---------------------------------------------------------------------------------------------

/// What `still_valid` says after each way a path can stop leading to the folder the watch
/// started on. `base` is a folder on the volume under test.
fn validity(base: &Path, label: &str) {
    // A `.git` replaced by another.
    let root = repo_at(&base.join("replaced-git"));
    let w = watch(&root);
    assert!(w.watcher.still_valid(), "{label}: valid at the start");
    eprintln!("FACT {label}: old .git: {}", describe(&root.join(".git")));
    std::fs::rename(root.join(".git"), root.join(".git-old")).unwrap();
    git(&root, ["init", "-q"]);
    eprintln!("FACT {label}: new .git: {}", describe(&root.join(".git")));
    assert!(
        !w.watcher.still_valid(),
        "{label}: a replaced .git is still called valid"
    );
    drop(w);

    // The watched folder renamed away.
    let root = repo_at(&base.join("moved-root"));
    let w = watch(&root);
    let moved = base.join("moved-root-away");
    let renamed = std::fs::rename(&root, &moved);
    eprintln!("FACT {label}: rename of the root = {renamed:?}");
    assert_eq!(
        w.watcher.still_valid(),
        renamed.is_err(),
        "{label}: moved root"
    );
    if renamed.is_ok() {
        // A new folder at the old path.
        std::fs::create_dir(&root).unwrap();
        eprintln!("FACT {label}: replaced root: {}", describe(&root));
        assert!(
            !w.watcher.still_valid(),
            "{label}: a new folder at the old path is called valid"
        );
    }
    drop(w);

    // A folder above the repository renamed.
    let outer = base.join("outer");
    let root = repo_at(&outer.join("inner").join("repo"));
    let w = watch(&root);
    let renamed = std::fs::rename(&outer, base.join("outer-away"));
    eprintln!("FACT {label}: rename of an ancestor = {renamed:?}");
    assert_eq!(
        w.watcher.still_valid(),
        renamed.is_err(),
        "{label}: moved ancestor"
    );
    if renamed.is_ok() {
        std::fs::create_dir_all(&root).unwrap();
        assert!(
            !w.watcher.still_valid(),
            "{label}: a new folder at the old path is called valid"
        );
    }
}

/// What `still_valid` says on NTFS for a replaced `.git`, a moved root and a moved ancestor.
///
/// Shown to fail (CI, both runners, NTFS and ReFS): in `identity` (`windows.rs`), the index
/// returned as a constant, `(u64::from(info.dwVolumeSerialNumber), 0)`.
#[test]
fn still_valid_on_ntfs() {
    let dir = TempDir::new("watch-win-valid");
    validity(dir.path(), "ntfs");
}

/// On ReFS the 64-bit file index the product compares is the head of a 128-bit id, which is not
/// guaranteed unique. Measured on a fresh volume: the folders made here differ in the 64-bit
/// index (`3000000000000704`, `3000000000000713`, `300000000000072c`), the low half of the 128-bit
/// id is zero, so no collision could be made; the replaced `.git` and root are called invalid.
/// This is "no collision reproduced", not a proof that none exists. The volume is a 2 GiB
/// virtual disk (1 GiB failed to format). Skips unless it may change the machine (see the top of
/// this file) and says so.
///
/// Mutation: as for `still_valid_on_ntfs`.
#[test]
fn still_valid_on_refs() {
    let Some(volume) = Volume::new("refs") else {
        return;
    };
    let base = volume.root().join("t");
    std::fs::create_dir_all(&base).unwrap();
    validity(&base, "refs");
}

// ---------------------------------------------------------------------------------------------
// Item 4: 8.3 short names
// ---------------------------------------------------------------------------------------------

/// A repository opened through its 8.3 short path, and files changed through short names.
///
/// Mutation that makes it fail (stated, not shown): in `canonical_local_dir` (`windows.rs`),
/// return `path` itself and not its canonical form; the short names then do not match the long
/// names of the records and the commit below becomes a rescan.
#[test]
fn short_names() {
    let dir = TempDir::new("watch-win-short");
    let root = repo_at(&dir.path().join("a repository with a long name"));
    let Some(short_root) = short_path(&root).filter(|s| *s != root) else {
        eprintln!("skipped: this volume makes no 8.3 names");
        return;
    };
    eprintln!(
        "FACT short: root {} is {}",
        root.display(),
        short_root.display()
    );
    let long_file = root.join("a file with a long name.txt");
    std::fs::write(&long_file, "x\n").unwrap();
    let short_file = short_path(&long_file).unwrap();
    std::fs::create_dir_all(root.join("node_modules")).unwrap();
    std::fs::write(root.join("node_modules").join("a.js"), "x\n").unwrap();
    let short_modules = short_path(&root.join("node_modules")).unwrap();
    eprintln!(
        "FACT short: {} and {}",
        short_file.display(),
        short_modules.display()
    );
    let short_git = short_path(&root.join(".git")).unwrap();
    eprintln!("FACT short: .git is {}", short_git.display());

    // A repository opened through its short path.
    let roots = WatchRoots {
        work_tree: Some(short_root.clone()),
        git_dir: short_root.join(".git"),
        common_dir: short_root.join(".git"),
    };
    let w = watch_roots(&roots, &root, || {});
    w.watcher.set_ignored_dirs([PathBuf::from("node_modules")]);

    // A file changed through its short name.
    std::fs::write(&short_file, "edited through the short name\n").unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    eprintln!("FACT short: a file through its short name: {seen:?}");
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");

    // A commit, which Git makes through the long names.
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "two"]);
    let (seen, _) = w.until_quiet(Changes::REFS | Changes::INDEX);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");

    // The ignored folder, changed through its long name: nothing.
    let heard = w.watcher.events_heard();
    std::fs::write(root.join("node_modules").join("b.js"), "x\n").unwrap();
    wait_heard(&w, heard);
    let seen = w.settle();
    assert!(seen.is_empty(), "an ignored folder gave {seen:?}");

    // The same folder through its short name. Measured on both runners: the system names the
    // folder as it was opened, so the record says `NODE_M~1\\c.js`, which is not the ignored name
    // and counts as a working file. One extra refresh, never a missed one, and never a rescan.
    let heard = w.watcher.events_heard();
    std::fs::write(short_modules.join("c.js"), "x\n").unwrap();
    wait_heard(&w, heard);
    let seen = w.settle();
    eprintln!("FACT short: the ignored folder through its short name: {seen:?}");
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

/// A ref written through the 8.3 name of the git dir (`GIT~1\refs\heads\x`) is reported as a
/// working file only: the record names `GIT~1`, which the classifier does not know as `.git`.
/// Measured on both runners. Git itself always uses `.git`, so this needs another program that
/// writes refs by short name; it would leave the branch list stale until the next refresh.
/// Kept out of the normal run until the watcher resolves short names (a fix in `classify.rs` or
/// `windows.rs`, not here).
#[test]
#[ignore = "a ref written through the 8.3 name of .git is seen only as a working file"]
fn a_ref_written_through_the_short_name_of_the_git_dir_is_refs() {
    let dir = TempDir::new("watch-win-short-git");
    let root = repo_at(&dir.path().join("a repository with a long name"));
    let short_git = short_path(&root.join(".git")).expect("8.3 names on this volume");
    assert_ne!(short_git, root.join(".git"), "8.3 names on this volume");
    let w = watch(&root);
    let refs = short_git.join("refs").join("heads");
    let mut n = 0;
    w.until_class(Changes::REFS, || {
        n += 1;
        std::fs::write(refs.join(format!("through-the-short-name-{n}")), "0\n").unwrap();
    });
}

// ---------------------------------------------------------------------------------------------
// Item 5: paths
// ---------------------------------------------------------------------------------------------

fn verbatim(path: &Path) -> PathBuf {
    let canonical = std::fs::canonicalize(path).unwrap();
    assert!(canonical.to_string_lossy().starts_with(r"\\?\"));
    canonical
}

/// A repository whose roots are given with the verbatim prefix is watched like any other.
///
/// Mutation (stated, not shown): in `record_path` (`records.rs`), drop the first character of
/// every name; the classes are then wrong and the assertions on them fail.
#[test]
fn a_repository_reached_through_a_verbatim_path() {
    let dir = TempDir::new("watch-win-verbatim");
    let root = repo(&dir);
    let prefixed = verbatim(&root);
    let roots = WatchRoots {
        work_tree: Some(prefixed.clone()),
        git_dir: prefixed.join(".git"),
        common_dir: prefixed.join(".git"),
    };
    let w = watch_roots(&roots, &root, || {});
    std::fs::write(root.join("a.txt"), "edited\n").unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
    git(&root, ["commit", "-q", "-am", "two"]);
    let (seen, _) = w.until_quiet(Changes::REFS | Changes::INDEX);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
    assert!(w.watcher.still_valid());
}

/// A repository reached through a `subst` drive is watched, whichever path a change is made by.
///
/// Mutation: as for the verbatim path (stated, not shown).
#[test]
fn a_repository_reached_through_a_subst_drive() {
    let dir = TempDir::new("watch-win-subst");
    let root = repo(&dir);
    let Some(drive) = DriveLetter::subst(dir.path()) else {
        return;
    };
    let through = PathBuf::from(format!("{}:\\repo", drive.letter));
    let roots = WatchRoots {
        work_tree: Some(through.clone()),
        git_dir: through.join(".git"),
        common_dir: through.join(".git"),
    };
    let w = watch_roots(&roots, &through, || {});
    // Changed through the drive, then through the real path.
    std::fs::write(through.join("a.txt"), "through the drive\n").unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
    std::fs::write(root.join("a.txt"), "through the path\n").unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
    git(&root, ["commit", "-q", "-am", "two"]);
    let (seen, _) = w.until_quiet(Changes::REFS | Changes::INDEX);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
    assert!(w.watcher.still_valid());
}

/// The path of `root` as a network client sees it: `\\localhost\<drive>$\<rest>`.
fn admin_share_path(root: &Path) -> Option<PathBuf> {
    let text = root.to_str()?;
    let mut chars = text.chars();
    let letter = chars.next()?;
    if chars.next() != Some(':') {
        return None;
    }
    let rest = chars.as_str().trim_start_matches('\\');
    Some(PathBuf::from(format!("\\\\localhost\\{letter}$\\{rest}")))
}

fn network_roots(work: &Path) -> WatchRoots {
    WatchRoots {
        work_tree: Some(work.to_path_buf()),
        git_dir: work.join(".git"),
        common_dir: work.join(".git"),
    }
}

/// A network volume is refused when the watch starts, by design (changes made by other machines
/// would not be reported): `NotLocal`, not a panic and not a watch that hears nothing.
///
/// Mutation (stated, not shown): in `is_remote` (`windows.rs`), return `false`; the start then
/// succeeds and the `NotLocal` assertions fail.
#[test]
fn a_repository_on_a_network_path_is_refused() {
    let dir = TempDir::new("watch-win-network");
    let root = repo(&dir);
    let Some(unc) = admin_share_path(&root) else {
        skip_or_fail_when_machine_wide("the temporary folder is not on a drive letter");
        return;
    };
    if !unc.exists() {
        skip_or_fail_when_machine_wide(&format!("{} is not reachable", unc.display()));
        return;
    }
    // A UNC path.
    match Watcher::start(&network_roots(&unc), |_| {}) {
        Err(CannotWatch::NotLocal(p)) => assert_eq!(p, unc),
        other => panic!("a UNC path: {other:?}"),
    }
    // A mapped drive.
    let letter = root.to_str().unwrap().chars().next().unwrap();
    let Some(drive) = DriveLetter::network(&format!("\\\\localhost\\{letter}$")) else {
        return;
    };
    let rest = root.to_str().unwrap()[3..].to_string();
    let mapped = PathBuf::from(format!("{}:\\{rest}", drive.letter));
    match Watcher::start(&network_roots(&mapped), |_| {}) {
        Err(CannotWatch::NotLocal(p)) => assert_eq!(p, mapped),
        other => panic!("a mapped drive: {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Item 10: the Windows twin of the symbolic link test
// ---------------------------------------------------------------------------------------------

/// A symbolic link to a folder is a working file and is not followed. Creating one needs a
/// privilege (an administrator, or developer mode): without it the test skips.
///
/// Mutation (stated, not shown): the watch has no hook for it; it pins what the system does
/// (`ReadDirectoryChangesW` does not cross a reparse point).
#[test]
fn a_symbolic_link_is_a_working_file_and_is_not_followed() {
    let dir = TempDir::new("watch-win-symlink");
    let root = repo(&dir);
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let w = watch(&root);
    let link = root.join("link");
    if let Err(e) = std::os::windows::fs::symlink_dir(&elsewhere, &link) {
        eprintln!("skipped: no privilege to make a symbolic link: {e}");
        return;
    }
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");

    let heard = w.watcher.events_heard();
    for i in 0..20 {
        std::fs::write(elsewhere.join(format!("behind-{i}.txt")), "x\n").unwrap();
    }
    std::fs::write(root.join("after.txt"), "a\n").unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
    let delta = w.watcher.events_heard() - heard;
    eprintln!("FACT symlink: {delta} events for 20 writes behind the link and one beside it");
    assert!(delta < 20, "{delta} events: the link was followed");
}
