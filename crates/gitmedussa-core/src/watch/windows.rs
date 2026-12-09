//! Windows: `ReadDirectoryChangesW` on one thread of ours. One directory handle per watched
//! folder (one for an ordinary repository; a linked worktree or a submodule adds its git
//! folder), each with a 64 KiB buffer, the largest size that also works on network drives.
//!
//! The thread waits on a control event and on one event per folder, with a time-out only while
//! a change is pending (the coalescing timer). With nothing pending it waits without end: an idle
//! watcher never wakes up.
//!
//! Each read is overlapped. A completed read is walked in place (`records.rs`, every offset
//! checked) and the read is armed again; between two reads the system keeps collecting changes
//! in its own buffer for the handle. Walking takes microseconds, so copying the records out to
//! re-arm first, as the watcher comparison suggested, would add 64 KiB per folder for no gain.
//! An overflow (zero bytes, or `ERROR_NOTIFY_ENUM_DIR`) and a malformed buffer are a rescan.
//! Any other failure (the folder was deleted: `ERROR_ACCESS_DENIED`) ends the watch with
//! [`super::WatchSignal::Lost`].
//!
//! The wait reports only the lowest signalled handle, so after each wake every folder whose
//! read has completed is read, in turn after the one reported (`turns.rs`): a folder that never
//! stops changing cannot starve the others until their buffers overflow.
//!
//! The object store is not excluded here, unlike on macOS: the git dir is one recursive handle,
//! and Windows has no way to leave a subtree out of it. Keeping `objects/` out would need
//! non-recursive handles on the git dir and recursive ones on each other folder of it (`refs/`,
//! `logs/`, `rebase-merge/` and the rest), several handles per repository, and folders Git
//! creates later would be missed. The cost of not doing it: a large fetch or gc writes objects
//! faster than they are read, the 64 KiB buffer (about 500 records of an object path) overflows,
//! and the signal is a rescan instead of refs. The records of `objects/` are still dropped by
//! the classifier when the buffer holds them.
//!
//! Panics. The thread catches a panic (`catch_unwind`) and reports the watch lost
//! ([`super::CannotWatch::Internal`]) in debug and test builds only: the release profile of the
//! workspace sets `panic = "abort"`, so there a panic ends the application. The record walk
//! checks every offset and length, and the wait's result is range-checked before it is used.
//!
//! Stopping (see [`Backend`]'s `Drop`): mark the hub stopped, set the control event, join the
//! thread. The thread, on its way out, cancels each pending read and waits for it to complete
//! before the buffer and the `OVERLAPPED` are freed, then closes its handles.

use std::os::windows::ffi::OsStrExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_INCOMPLETE, ERROR_NOTIFY_ENUM_DIR, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDriveTypeW, GetVolumePathNameW, ReadDirectoryChangesW,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_CREATION, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, ResetEvent, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::hub::{in_callback_of, CallbackScope, Hub};
use super::records::{record_changes, record_path, walk};
use super::turns::in_turn;
use super::{check_dir, CannotWatch, Changes};

/// The size of each read buffer.
const BUFFER_BYTES: usize = 64 * 1024;

/// What a read reports. Not the last-access time: it would make every read an event.
const FILTER: u32 = FILE_NOTIFY_CHANGE_FILE_NAME
    | FILE_NOTIFY_CHANGE_DIR_NAME
    | FILE_NOTIFY_CHANGE_ATTRIBUTES
    | FILE_NOTIFY_CHANGE_SIZE
    | FILE_NOTIFY_CHANGE_LAST_WRITE
    | FILE_NOTIFY_CHANGE_CREATION;

/// `DRIVE_REMOTE` (`fileapi.h`; its binding lives in a feature not otherwise needed).
const DRIVE_REMOTE: u32 = 4;

/// At most this many folders: the work tree, the git dir, the common dir.
const MAX_DIRS: usize = 3;

/// An event object, closed when dropped.
struct Event(HANDLE);

// SAFETY: an event handle may be used from any thread.
unsafe impl Send for Event {}
// SAFETY: as above; `SetEvent` and waits are thread-safe.
unsafe impl Sync for Event {}

impl Event {
    fn new(manual_reset: bool) -> Option<Event> {
        // SAFETY: no security attributes, not signalled, no name.
        let handle = unsafe { CreateEventW(ptr::null(), i32::from(manual_reset), 0, ptr::null()) };
        (!handle.is_null()).then_some(Event(handle))
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: the handle from `CreateEventW`, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// What the owner shares with the thread: the event that wakes it to stop (or, in tests, to
/// take injected events).
struct Control {
    event: Event,
    #[cfg(test)]
    injected: std::sync::Mutex<Vec<Injected>>,
}

#[cfg(test)]
enum Injected {
    Records(usize, Vec<u8>),
    Overflow,
}

/// The watcher thread.
pub(super) struct Backend {
    hub: Arc<Hub>,
    control: Arc<Control>,
    thread: Option<JoinHandle<()>>,
}

impl Backend {
    /// Starts the thread and waits until it has opened every folder and armed every first read,
    /// so a folder that cannot be read is a [`CannotWatch`] here, not a later signal.
    pub(super) fn start(hub: &Arc<Hub>) -> Result<Backend, CannotWatch> {
        let roots = hub.classifier().watch_roots();
        if roots.len() > MAX_DIRS {
            return Err(CannotWatch::Internal);
        }
        let event =
            Event::new(false).ok_or_else(|| CannotWatch::StartFailed("CreateEventW".into()))?;
        let control = Arc::new(Control {
            event,
            #[cfg(test)]
            injected: std::sync::Mutex::new(Vec::new()),
        });
        let (ready_tx, ready_rx) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("gitmedussa-watch".into())
            .stack_size(256 * 1024)
            .spawn({
                let hub = Arc::clone(hub);
                let control = Arc::clone(&control);
                move || run(&hub, &control, roots, ready_tx)
            })
            .map_err(|e| CannotWatch::StartFailed(format!("thread: {e}")))?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Backend {
                hub: Arc::clone(hub),
                control,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(CannotWatch::Internal)
            }
        }
    }

    #[cfg(test)]
    fn inject(&self, injected: Injected) {
        self.control
            .injected
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(injected);
        // SAFETY: the control event lives as long as `control`.
        unsafe { SetEvent(self.control.event.0) };
    }

    #[cfg(test)]
    pub(super) fn inject_records(&self, root: usize, bytes: Vec<u8>) {
        self.inject(Injected::Records(root, bytes));
    }

    #[cfg(test)]
    pub(super) fn inject_change(&self, path: &Path) {
        let roots = self.hub.classifier().watch_roots();
        let (i, rel) = roots
            .iter()
            .enumerate()
            .find_map(|(i, root)| path.strip_prefix(root).ok().map(|rel| (i, rel)))
            .expect("a path below a watched folder");
        let name = rel.to_str().expect("a UTF-8 test path");
        self.inject_records(i, super::records::tests::chain(&[(3, name)]));
    }

    #[cfg(test)]
    pub(super) fn inject_overflow(&self) {
        self.inject(Injected::Overflow);
    }
}

impl Drop for Backend {
    /// Ordering argument (no sink call after this returns): `stop` sets the stopped mark, then
    /// the control event wakes the thread, which returns at its next wait; `join` returns only
    /// once the thread has ended, and the sink is only ever called on that thread. Then the sink
    /// is released.
    ///
    /// Called from inside the sink (on the thread itself), joining would wait for itself: the
    /// thread is left to end on its own once the sink returns (it sees the control event), and
    /// the sink is dropped with the hub.
    fn drop(&mut self) {
        self.hub.stop();
        // SAFETY: the control event lives as long as `control`.
        unsafe { SetEvent(self.control.event.0) };
        let inside = in_callback_of(&self.hub);
        if let Some(thread) = self.thread.take() {
            if !inside {
                let _ = thread.join();
            }
        }
        if !inside {
            self.hub.release_sink();
        }
    }
}

/// The thread: opens the folders, arms the first reads, reports to `start`, then watches.
fn run(
    hub: &Hub,
    control: &Control,
    roots: Vec<PathBuf>,
    ready: SyncSender<Result<(), CannotWatch>>,
) {
    // Every sink call of this watcher happens on this thread.
    let _scope = CallbackScope::enter(hub);
    let mut dirs = Vec::with_capacity(roots.len());
    for root in roots {
        match Dir::open(root) {
            Ok(dir) => dirs.push(dir),
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        }
    }
    for dir in &mut dirs {
        if let Err(code) = dir.arm() {
            let _ = ready.send(Err(CannotWatch::StartFailed(format!(
                "ReadDirectoryChangesW: error {code}"
            ))));
            return;
        }
    }
    let _ = ready.send(Ok(()));
    drop(ready);
    if catch_unwind(AssertUnwindSafe(|| watch(hub, control, &mut dirs))).is_err() {
        let _ = catch_unwind(AssertUnwindSafe(|| hub.lose(CannotWatch::Internal)));
    }
    // `dirs` is dropped here: each cancels and waits for its pending read, then closes.
}

/// The wait loop. Returns when stopped or when the watch is lost.
fn watch(hub: &Hub, control: &Control, dirs: &mut [Dir]) {
    let mut tick: Option<Instant> = None;
    loop {
        // The timer first: under a steady stream of events the wait below would always return
        // an event, never the time-out.
        if tick.is_some_and(|at| at <= Instant::now()) {
            tick = hub.on_timer(Instant::now());
        }
        let timeout = match tick {
            None => INFINITE,
            Some(at) => millis_until(at),
        };
        let mut handles: [HANDLE; 1 + MAX_DIRS] = [ptr::null_mut(); 1 + MAX_DIRS];
        handles[0] = control.event.0;
        for (slot, dir) in handles[1..].iter_mut().zip(dirs.iter()) {
            *slot = dir.event.0;
        }
        let count = 1 + dirs.len();
        // SAFETY: the first `count` handles are live events owned by `control` and `dirs`.
        let woke = unsafe { WaitForMultipleObjects(count as u32, handles.as_ptr(), 0, timeout) };
        if woke == WAIT_TIMEOUT {
            continue;
        }
        let index = woke.wrapping_sub(WAIT_OBJECT_0) as usize;
        if index == 0 {
            if hub.is_stopped() {
                return;
            }
            #[cfg(test)]
            for injected in
                std::mem::take(&mut *control.injected.lock().unwrap_or_else(|e| e.into_inner()))
            {
                let (changes, raw) = match injected {
                    Injected::Records(i, bytes) => records_changes(hub, &dirs[i].root, &bytes),
                    Injected::Overflow => (Changes::RESCAN, 1),
                };
                if let Some(at) = hub.on_changes(changes, raw, Instant::now()) {
                    tick = Some(at);
                }
            }
            continue;
        }
        let woke = index - 1;
        if woke >= dirs.len() {
            // WAIT_FAILED or an abandoned wait: nothing more can be waited for.
            // SAFETY: reads the calling thread's last error.
            hub.lose(CannotWatch::ReadFailed(unsafe { GetLastError() }));
            return;
        }
        // The wait reports only the lowest signalled handle; see `turns.rs`.
        let mut done = [false; MAX_DIRS];
        for ((slot, dir), i) in done.iter_mut().zip(dirs.iter()).zip(0..) {
            // SAFETY: a live event owned by `dir`; a zero time-out only reads its state (a
            // manual-reset event stays set).
            *slot = i == woke || unsafe { WaitForSingleObject(dir.event.0, 0) } == WAIT_OBJECT_0;
        }
        for i in in_turn(woke, dirs.len(), |i| done.get(i).copied().unwrap_or(false)) {
            let Some(dir) = dirs.get_mut(i) else {
                continue;
            };
            match read_one(hub, dir) {
                Some(Some(at)) => tick = Some(at),
                Some(None) => {}
                None => return,
            }
        }
    }
}

/// Takes the completed read of `dir`, re-arms it and adds its classes to the hub. Returns the
/// time a timer is due if one must be armed, or `None` when the watch was lost.
fn read_one(hub: &Hub, dir: &mut Dir) -> Option<Option<Instant>> {
    let (changes, raw) = match dir.complete() {
        Completion::NotYet => return Some(None),
        Completion::Bytes(len) => records_changes(hub, &dir.root, dir.bytes(len)),
        Completion::Overflow => (Changes::RESCAN, 1),
        Completion::Failed(code) => {
            hub.lose(CannotWatch::ReadFailed(code));
            return None;
        }
    };
    if let Err(code) = dir.arm() {
        hub.lose(CannotWatch::ReadFailed(code));
        return None;
    }
    Some(hub.on_changes(changes, raw, Instant::now()))
}

/// The volume serial number and file index of the folder at `path` (see `Watcher::still_valid`).
pub(crate) fn identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let folder = std::fs::OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .ok()?;
    // SAFETY: `BY_HANDLE_FILE_INFORMATION` holds only integers, so all zeros is a valid value.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a handle open for the duration of the call and a buffer of the right type.
    let ok = unsafe { GetFileInformationByHandle(folder.as_raw_handle(), &mut info) };
    (ok != 0).then(|| {
        let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
        (u64::from(info.dwVolumeSerialNumber), index)
    })
}

/// Milliseconds from now until `at`, rounded up, below `INFINITE`.
fn millis_until(at: Instant) -> u32 {
    let micros = at.saturating_duration_since(Instant::now()).as_micros();
    micros.div_ceil(1000).min(u128::from(INFINITE - 1)) as u32
}

/// The classes of a buffer of records read on the folder `root`, and the number of records.
fn records_changes(hub: &Hub, root: &Path, bytes: &[u8]) -> (Changes, u64) {
    let mut raw = 0u64;
    let changes = hub.classify_with(|classifier, ignored| {
        let mut changes = Changes::NONE;
        let walked = walk(bytes, |action, name| {
            raw += 1;
            if !changes.contains(Changes::RESCAN) {
                let path = root.join(record_path(name));
                changes |= record_changes(action, &path, classifier, ignored);
            }
        });
        if walked.is_err() {
            changes |= Changes::RESCAN;
        }
        changes
    });
    (changes, raw.max(1))
}

enum Completion {
    /// The event was set but the read is still running (not expected).
    NotYet,
    Bytes(usize),
    Overflow,
    Failed(u32),
}

/// One watched folder: its handle, its read buffer and the state of its read.
struct Dir {
    root: PathBuf,
    handle: HANDLE,
    event: Event,
    /// Boxed so it does not move while a read is pending.
    overlapped: Box<OVERLAPPED>,
    /// `u32`s, so the buffer is DWORD-aligned as the call requires; never resized.
    buffer: Vec<u32>,
    pending: bool,
}

impl Dir {
    fn open(root: PathBuf) -> Result<Dir, CannotWatch> {
        let wide: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: a NUL-terminated path that lives for the call; the other arguments are
        // constants or null. Share modes let others write, rename and delete in the folder.
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            // SAFETY: reads the calling thread's last error.
            let code = unsafe { GetLastError() };
            return Err(CannotWatch::StartFailed(format!(
                "CreateFileW: error {code}"
            )));
        }
        let Some(event) = Event::new(true) else {
            // SAFETY: the handle just opened, closed once.
            unsafe { CloseHandle(handle) };
            return Err(CannotWatch::StartFailed("CreateEventW".into()));
        };
        Ok(Dir {
            root,
            handle,
            event,
            // SAFETY: OVERLAPPED is plain data; all zeros is its documented initial state.
            overlapped: Box::new(unsafe { std::mem::zeroed() }),
            buffer: vec![0u32; BUFFER_BYTES / 4],
            pending: false,
        })
    }

    /// Starts the next read. Returns the error code if the call fails.
    fn arm(&mut self) -> Result<(), u32> {
        // SAFETY: OVERLAPPED is plain data; all zeros is its documented initial state, and no
        // read is pending (`pending` is false here) so the system does not use it.
        *self.overlapped = unsafe { std::mem::zeroed() };
        self.overlapped.hEvent = self.event.0;
        // SAFETY: resets our own event before the read that will set it.
        unsafe { ResetEvent(self.event.0) };
        // SAFETY: the buffer (BUFFER_BYTES, DWORD-aligned) and the OVERLAPPED are heap
        // allocations owned by `self`; neither moves nor is freed while the read is pending,
        // because `Drop` cancels the read and waits for it to complete first.
        let ok = unsafe {
            ReadDirectoryChangesW(
                self.handle,
                self.buffer.as_mut_ptr().cast(),
                BUFFER_BYTES as u32,
                1,
                FILTER,
                ptr::null_mut(),
                &mut *self.overlapped,
                None,
            )
        };
        if ok == 0 {
            // SAFETY: reads the calling thread's last error.
            return Err(unsafe { GetLastError() });
        }
        self.pending = true;
        Ok(())
    }

    /// The result of the read whose event is set.
    fn complete(&mut self) -> Completion {
        let mut bytes = 0u32;
        // SAFETY: the handle and OVERLAPPED of the read started by `arm`; with its event set the
        // call does not wait (`bWait` false).
        let ok = unsafe { GetOverlappedResult(self.handle, &*self.overlapped, &mut bytes, 0) };
        if ok == 0 {
            // SAFETY: reads the calling thread's last error.
            let code = unsafe { GetLastError() };
            if code == ERROR_IO_INCOMPLETE {
                return Completion::NotYet;
            }
            self.pending = false;
            return if code == ERROR_NOTIFY_ENUM_DIR {
                Completion::Overflow
            } else {
                Completion::Failed(code)
            };
        }
        self.pending = false;
        if bytes == 0 {
            Completion::Overflow
        } else {
            Completion::Bytes(bytes as usize)
        }
    }

    /// The first `len` bytes of the buffer, after a completed read.
    fn bytes(&self, len: usize) -> &[u8] {
        let len = len.min(BUFFER_BYTES);
        // SAFETY: the buffer holds BUFFER_BYTES initialised bytes (BUFFER_BYTES / 4 `u32`s), no
        // read is pending (the caller completed it), `len` is clamped, and `u8` needs no
        // alignment.
        unsafe { std::slice::from_raw_parts(self.buffer.as_ptr().cast::<u8>(), len) }
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        if self.pending {
            let mut bytes = 0u32;
            // SAFETY: cancels the read this folder started, then waits (`bWait` true) until it
            // has completed, with ERROR_OPERATION_ABORTED or with data. After that the system no
            // longer writes to the buffer or the OVERLAPPED, which are freed after this function.
            unsafe {
                CancelIoEx(self.handle, &*self.overlapped);
                GetOverlappedResult(self.handle, &*self.overlapped, &mut bytes, 1);
            }
        }
        // SAFETY: the directory handle from `CreateFileW`, closed once; the event closes itself
        // after this (field drop).
        unsafe { CloseHandle(self.handle) };
    }
}

/// Checks `path` (see [`check_dir`]) and that it is not on a network drive, and returns its
/// canonical form (long names, `\\?\` prefix), so that joined record names match it.
pub(super) fn canonical_local_dir(path: &Path) -> Result<PathBuf, CannotWatch> {
    check_dir(path)?;
    let canonical =
        std::fs::canonicalize(path).map_err(|_| CannotWatch::Unreadable(path.to_path_buf()))?;
    if is_remote(&canonical) {
        return Err(CannotWatch::NotLocal(path.to_path_buf()));
    }
    Ok(canonical)
}

/// True for a UNC path or a mapped network drive. When the volume cannot be found, false: the
/// start call then decides.
fn is_remote(path: &Path) -> bool {
    if path.to_string_lossy().starts_with(r"\\?\UNC\") {
        return true;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut volume = [0u16; 1024];
    // SAFETY: a NUL-terminated path, and a buffer whose length is passed.
    let ok = unsafe { GetVolumePathNameW(wide.as_ptr(), volume.as_mut_ptr(), volume.len() as u32) };
    if ok == 0 {
        return false;
    }
    // SAFETY: `volume` now holds a NUL-terminated volume path.
    unsafe { GetDriveTypeW(volume.as_ptr()) == DRIVE_REMOTE }
}
