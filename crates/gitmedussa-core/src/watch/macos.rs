//! macOS: one FSEvents stream for all the folders of a repository, delivered on a serial dispatch
//! queue. The code owns no thread: libdispatch runs the callback and the timer on a worker it
//! owns, one at a time (the queue is serial).
//!
//! The few CoreFoundation, FSEvents and libdispatch functions are declared by hand, as the
//! watcher comparison measured; every signature and constant is taken from the SDK headers
//! (`FSEvents.h`, `CFString.h`, `CFArray.h`, `dispatch/queue.h`, `dispatch/time.h`,
//! `sys/mount.h`, `sys/fcntl.h`, `sys/resource.h`).
//!
//! Lifetimes. What the callbacks use lives in [`Ctx`], in an `Arc`. The stream holds one count
//! (FSEvents calls the context's retain at creation and its release when it frees the stream),
//! [`Backend`] holds one, and every armed timer holds one. The queue is owned by [`Ctx`] and
//! released when the last count goes; libdispatch also keeps a queue alive while it has work
//! items pending or running ("the queue is retained by the system until the block has run to
//! completion", `dispatch_async`).
//!
//! Stopping (see [`Backend`]'s `Drop`): mark the hub stopped, stop and invalidate the stream,
//! then run an empty work item synchronously on the queue. The queue is serial, so when that
//! returns every callback or timer that started before has ended, and every one that starts
//! after sees the stopped mark and does nothing. Only then is the sink released.

use std::ffi::{c_char, c_void, CStr, OsStr};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Instant;

use super::budget::{path_budget, reserve, Reservation};
use super::fsevents_flags::event_changes;
use super::hub::{in_callback_of, CallbackScope, Hub};
use super::{check_dir, CannotWatch, Changes, FSEVENTS_LATENCY};

/// Folders watched by all live streams of the process (see `budget.rs`).
static LIVE_PATHS: AtomicUsize = AtomicUsize::new(0);

mod ffi {
    use std::ffi::{c_char, c_int, c_void};

    pub type CFTypeRef = *const c_void;
    pub type CFIndex = isize;
    pub type FSEventStreamRef = *mut c_void;
    pub type DispatchQueue = *mut c_void;

    /// `FSEventStreamCallback` (`FSEvents.h`). Without `kFSEventStreamCreateFlagUseCFTypes`,
    /// `event_paths` is a `char **`.
    pub type Callback = extern "C" fn(
        stream: *const c_void,
        info: *mut c_void,
        count: usize,
        event_paths: *mut c_void,
        flags: *const u32,
        ids: *const u64,
    );

    /// `FSEventStreamContext` (`FSEvents.h`); 40 bytes, checked against the header.
    #[repr(C)]
    pub struct FSEventStreamContext {
        pub version: CFIndex,
        pub info: *mut c_void,
        pub retain: Option<extern "C" fn(*const c_void) -> *const c_void>,
        pub release: Option<extern "C" fn(*const c_void)>,
        pub copy_description: Option<extern "C" fn(*const c_void) -> CFTypeRef>,
    }

    /// Opaque `CFArrayCallBacks`; only its address is used.
    #[repr(C)]
    pub struct CFArrayCallBacks {
        _private: [u8; 0],
    }

    /// `struct statfs` with 64-bit inodes (`sys/mount.h`); 2168 bytes, `f_flags` at 64, checked
    /// against the header.
    #[repr(C)]
    pub struct Statfs {
        pub f_bsize: u32,
        pub f_iosize: i32,
        pub f_blocks: u64,
        pub f_bfree: u64,
        pub f_bavail: u64,
        pub f_files: u64,
        pub f_ffree: u64,
        pub f_fsid: [i32; 2],
        pub f_owner: u32,
        pub f_type: u32,
        pub f_flags: u32,
        pub f_fssubtype: u32,
        pub f_fstypename: [c_char; 16],
        pub f_mntonname: [c_char; 1024],
        pub f_mntfromname: [c_char; 1024],
        pub f_flags_ext: u32,
        pub f_reserved: [u32; 7],
    }

    /// `struct rlimit` (`sys/resource.h`).
    #[repr(C)]
    pub struct Rlimit {
        pub cur: u64,
        pub max: u64,
    }

    pub const UTF8: u32 = 0x0800_0100; // kCFStringEncodingUTF8
    pub const SINCE_NOW: u64 = u64::MAX; // kFSEventStreamEventIdSinceNow
    pub const FLAG_WATCH_ROOT: u32 = 0x0000_0004; // kFSEventStreamCreateFlagWatchRoot
    pub const FLAG_FILE_EVENTS: u32 = 0x0000_0010; // kFSEventStreamCreateFlagFileEvents
    pub const DISPATCH_TIME_NOW: u64 = 0;
    pub const MNT_LOCAL: u32 = 0x0000_1000;
    pub const F_GETPATH: c_int = 50;
    pub const MAXPATHLEN: usize = 1024;
    pub const RLIMIT_NOFILE: c_int = 8;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        pub static kCFTypeArrayCallBacks: CFArrayCallBacks;
        pub fn CFStringCreateWithBytes(
            alloc: CFTypeRef,
            bytes: *const u8,
            num_bytes: CFIndex,
            encoding: u32,
            is_external_representation: u8,
        ) -> CFTypeRef;
        pub fn CFArrayCreate(
            alloc: CFTypeRef,
            values: *const CFTypeRef,
            num_values: CFIndex,
            callbacks: *const CFArrayCallBacks,
        ) -> CFTypeRef;
        pub fn CFRelease(cf: CFTypeRef);
    }

    #[link(name = "CoreServices", kind = "framework")]
    extern "C" {
        pub fn FSEventStreamCreate(
            alloc: CFTypeRef,
            callback: Callback,
            context: *mut FSEventStreamContext,
            paths: CFTypeRef,
            since_when: u64,
            latency: f64,
            flags: u32,
        ) -> FSEventStreamRef;
        pub fn FSEventStreamSetExclusionPaths(stream: FSEventStreamRef, paths: CFTypeRef) -> u8;
        pub fn FSEventStreamSetDispatchQueue(stream: FSEventStreamRef, queue: DispatchQueue);
        pub fn FSEventStreamStart(stream: FSEventStreamRef) -> u8;
        pub fn FSEventStreamStop(stream: FSEventStreamRef);
        pub fn FSEventStreamInvalidate(stream: FSEventStreamRef);
        pub fn FSEventStreamRelease(stream: FSEventStreamRef);
    }

    // libdispatch and libc, both in libSystem.
    extern "C" {
        pub fn dispatch_queue_create(label: *const c_char, attr: *const c_void) -> DispatchQueue;
        pub fn dispatch_release(object: *mut c_void);
        pub fn dispatch_sync_f(
            queue: DispatchQueue,
            context: *mut c_void,
            work: extern "C" fn(*mut c_void),
        );
        pub fn dispatch_after_f(
            when: u64,
            queue: DispatchQueue,
            context: *mut c_void,
            work: extern "C" fn(*mut c_void),
        );
        #[cfg(test)]
        pub fn dispatch_async_f(
            queue: DispatchQueue,
            context: *mut c_void,
            work: extern "C" fn(*mut c_void),
        );
        pub fn dispatch_time(when: u64, delta: i64) -> u64;
        pub fn getrlimit(resource: c_int, rlp: *mut Rlimit) -> c_int;
        pub fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
        #[cfg_attr(target_arch = "x86_64", link_name = "fstatfs$INODE64")]
        pub fn fstatfs(fd: c_int, buf: *mut Statfs) -> c_int;
    }
}

/// A serial dispatch queue, owning one retain.
struct Queue(NonNull<c_void>);

// SAFETY: dispatch queues are thread-safe objects; the pointer is only passed to libdispatch.
unsafe impl Send for Queue {}
// SAFETY: as above.
unsafe impl Sync for Queue {}

impl Queue {
    fn new() -> Option<Queue> {
        let label = c"gitmedussa.watch";
        // SAFETY: a NUL-terminated label and a null attribute (DISPATCH_QUEUE_SERIAL).
        let queue = unsafe { ffi::dispatch_queue_create(label.as_ptr(), ptr::null()) };
        NonNull::new(queue).map(Queue)
    }

    fn raw(&self) -> ffi::DispatchQueue {
        self.0.as_ptr()
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        // SAFETY: gives back the retain from `dispatch_queue_create`. Work items still pending
        // or running hold their own reference (libdispatch), so this never frees a busy queue.
        unsafe { ffi::dispatch_release(self.0.as_ptr()) }
    }
}

/// A CoreFoundation object, owning one retain.
struct Cf(NonNull<c_void>);

impl Cf {
    fn new(object: ffi::CFTypeRef) -> Option<Cf> {
        NonNull::new(object.cast_mut()).map(Cf)
    }

    fn raw(&self) -> ffi::CFTypeRef {
        self.0.as_ptr()
    }

    /// A `CFArray` of `CFString`s, one per path.
    fn paths(paths: &[PathBuf]) -> Result<Cf, CannotWatch> {
        let failed = || CannotWatch::StartFailed("CFStringCreateWithBytes".into());
        let mut strings = Vec::with_capacity(paths.len());
        for path in paths {
            let bytes = path.as_os_str().as_bytes();
            let len = ffi::CFIndex::try_from(bytes.len()).map_err(|_| failed())?;
            // SAFETY: `bytes` is valid for `len` bytes during the call; the default allocator
            // (null). Returns null on failure (for example bytes that are not UTF-8).
            let string = unsafe {
                ffi::CFStringCreateWithBytes(ptr::null(), bytes.as_ptr(), len, ffi::UTF8, 0)
            };
            strings.push(Cf::new(string).ok_or_else(failed)?);
        }
        let values: Vec<ffi::CFTypeRef> = strings.iter().map(Cf::raw).collect();
        // SAFETY: `values` holds `values.len()` live CFStrings; the type callbacks retain each
        // one in the array, so `strings` can release theirs after.
        let array = unsafe {
            ffi::CFArrayCreate(
                ptr::null(),
                values.as_ptr(),
                values.len() as ffi::CFIndex,
                &ffi::kCFTypeArrayCallBacks,
            )
        };
        Cf::new(array).ok_or_else(|| CannotWatch::StartFailed("CFArrayCreate".into()))
    }
}

impl Drop for Cf {
    fn drop(&mut self) {
        // SAFETY: gives back the retain from the Create call.
        unsafe { ffi::CFRelease(self.0.as_ptr()) }
    }
}

/// What the stream's callback and the timers use. Always in an `Arc`; the pointer given to
/// FSEvents and to libdispatch is the `Arc`'s.
struct Ctx {
    hub: Arc<Hub>,
    queue: Queue,
}

impl Ctx {
    /// Classifies one batch of events and arms the timer if the hub asks for it. Runs on the
    /// queue.
    fn batch<'a>(&self, events: impl Iterator<Item = (Option<&'a Path>, u32)>, raw: usize) {
        if self.hub.is_stopped() {
            return;
        }
        let changes = self.hub.classify_with(|classifier, ignored| {
            let mut changes = Changes::NONE;
            for (path, flags) in events {
                if changes.contains(Changes::RESCAN) {
                    break;
                }
                changes |= match path {
                    Some(path) => event_changes(flags, path, classifier, ignored),
                    None => Changes::RESCAN,
                };
            }
            changes
        });
        if let Some(at) = self.hub.on_changes(changes, raw as u64, Instant::now()) {
            self.arm(at);
        }
    }

    /// Schedules [`on_timer`] on the queue at `at`, giving it a count of its own.
    fn arm(&self, at: Instant) {
        let delay = at.saturating_duration_since(Instant::now());
        let nanos = i64::try_from(delay.as_nanos()).unwrap_or(i64::MAX);
        let raw = self as *const Ctx;
        // SAFETY: `self` is the payload of an `Arc<Ctx>` whose count the caller holds (FSEvents'
        // retain during a callback, or a timer's own count), so the count can be raised; the
        // timer takes it back with `Arc::from_raw`.
        unsafe { Arc::increment_strong_count(raw) };
        // SAFETY: a valid queue and a context that stays alive until `on_timer` runs (the count
        // raised above).
        unsafe {
            let when = ffi::dispatch_time(ffi::DISPATCH_TIME_NOW, nanos);
            ffi::dispatch_after_f(when, self.queue.raw(), raw.cast_mut().cast(), on_timer);
        }
    }

    /// Runs `f` as this hub's callback; a panic is caught here, at the C boundary, and the watch
    /// is reported lost.
    fn guarded(&self, f: impl FnOnce()) {
        let _scope = CallbackScope::enter(&self.hub);
        if catch_unwind(AssertUnwindSafe(f)).is_err() {
            let _ = catch_unwind(AssertUnwindSafe(|| self.hub.lose(CannotWatch::Internal)));
        }
    }
}

/// The stream's callback.
extern "C" fn on_events(
    _stream: *const c_void,
    info: *mut c_void,
    count: usize,
    event_paths: *mut c_void,
    flags: *const u32,
    _ids: *const u64,
) {
    if info.is_null() {
        return;
    }
    // SAFETY: `info` is the `Arc<Ctx>` pointer given at creation, and FSEvents holds a count on
    // it (context retain) until the stream is freed, which is after its last callback.
    let ctx = unsafe { &*(info as *const Ctx) };
    ctx.guarded(|| {
        let usable = count > 0 && !event_paths.is_null() && !flags.is_null();
        let (paths, flags): (&[*const c_char], &[u32]) = if usable {
            // SAFETY: without the UseCFTypes flag FSEvents passes `count` C string pointers and
            // `count` flags, valid for the duration of the callback.
            unsafe {
                (
                    std::slice::from_raw_parts(event_paths as *const *const c_char, count),
                    std::slice::from_raw_parts(flags, count),
                )
            }
        } else {
            (&[], &[])
        };
        let events = paths.iter().zip(flags).map(|(p, f)| (c_path(*p), *f));
        if count > 0 && !usable {
            // Events whose paths or flags are missing: nothing can be trusted.
            let broken = std::iter::once((None, 0));
            ctx.batch(broken, count);
        } else {
            ctx.batch(events, count);
        }
    });
}

/// The path of a NUL-terminated C string from FSEvents, or `None` for a null pointer.
fn c_path<'a>(p: *const c_char) -> Option<&'a Path> {
    if p.is_null() {
        return None;
    }
    // SAFETY: FSEvents passes NUL-terminated strings valid for the duration of the callback, and
    // the path is used only within it.
    let bytes = unsafe { CStr::from_ptr(p) }.to_bytes();
    Some(Path::new(OsStr::from_bytes(bytes)))
}

/// The timer: sends the pending classes if due, or arms itself again.
extern "C" fn on_timer(raw: *mut c_void) {
    if raw.is_null() {
        return;
    }
    // SAFETY: `raw` carries the count `Ctx::arm` raised for this timer; it is taken back here
    // and dropped at the end.
    let ctx = unsafe { Arc::from_raw(raw as *const Ctx) };
    ctx.guarded(|| {
        if let Some(at) = ctx.hub.on_timer(Instant::now()) {
            ctx.arm(at);
        }
    });
}

/// FSEvents' retain of the context.
extern "C" fn ctx_retain(info: *const c_void) -> *const c_void {
    let _ = catch_unwind(|| {
        if !info.is_null() {
            // SAFETY: `info` is the `Arc<Ctx>` pointer given at creation, alive because the
            // caller (FSEvents or `start`) holds a count while it asks for another.
            unsafe { Arc::increment_strong_count(info as *const Ctx) }
        }
    });
    info
}

/// FSEvents' release of the context, when it frees the stream.
extern "C" fn ctx_release(info: *const c_void) {
    // Dropping the last count drops the sink, which is the owner's code: catch a panic there.
    let _ = catch_unwind(|| {
        if !info.is_null() {
            // SAFETY: gives back the count `ctx_retain` took.
            unsafe { Arc::decrement_strong_count(info as *const Ctx) }
        }
    });
}

/// The empty work item that waits for the queue (see the module notes).
extern "C" fn barrier(_: *mut c_void) {}

/// A started FSEvents stream and its share of the context.
pub(super) struct Backend {
    stream: NonNull<c_void>,
    /// One count of the `Arc<Ctx>`, from `Arc::into_raw`, given back in `drop`.
    ctx: *const Ctx,
    _reservation: Reservation,
}

// SAFETY: the stream is only touched by `drop` (which has the backend to itself) and, in tests,
// by `inject`, which only reads the queue pointer; FSEvents and libdispatch calls may be made
// from any thread. `ctx` points into an `Arc` of a `Send + Sync` type.
unsafe impl Send for Backend {}
// SAFETY: as above; `&Backend` gives access to nothing that is not thread-safe.
unsafe impl Sync for Backend {}

impl Backend {
    pub(super) fn start(hub: &Arc<Hub>) -> Result<Backend, CannotWatch> {
        let roots = hub.classifier().watch_roots();
        let budget = path_budget(open_file_soft_limit());
        let reservation = reserve(&LIVE_PATHS, roots.len(), budget)
            .ok_or(CannotWatch::TooManyWatches { limit: budget })?;
        let paths = Cf::paths(&roots)?;
        let excluded = Cf::paths(&[hub.classifier().objects_dir()])?;
        let queue =
            Queue::new().ok_or_else(|| CannotWatch::StartFailed("dispatch_queue_create".into()))?;
        let ctx = Arc::into_raw(Arc::new(Ctx {
            hub: Arc::clone(hub),
            queue,
        }));
        let mut context = ffi::FSEventStreamContext {
            version: 0,
            info: ctx.cast_mut().cast(),
            retain: Some(ctx_retain),
            release: Some(ctx_release),
            copy_description: None,
        };
        // SAFETY: a valid callback, context (copied by FSEvents, which retains `info`) and array
        // of paths; FSEvents keeps its own copy of the paths.
        let stream = unsafe {
            ffi::FSEventStreamCreate(
                ptr::null(),
                on_events,
                &mut context,
                paths.raw(),
                ffi::SINCE_NOW,
                FSEVENTS_LATENCY.as_secs_f64(),
                ffi::FLAG_FILE_EVENTS | ffi::FLAG_WATCH_ROOT,
            )
        };
        let Some(stream) = NonNull::new(stream) else {
            // SAFETY: gives back our own count; FSEvents made no stream to hold one.
            drop(unsafe { Arc::from_raw(ctx) });
            return Err(CannotWatch::StartFailed("FSEventStreamCreate".into()));
        };
        // SAFETY: `stream` is a new stream, not started yet; `ctx` is alive (our count).
        let started = unsafe {
            // Drops the object store in the kernel: an optimisation, so a failure is ignored
            // (the classifier drops those paths anyway).
            ffi::FSEventStreamSetExclusionPaths(stream.as_ptr(), excluded.raw());
            ffi::FSEventStreamSetDispatchQueue(stream.as_ptr(), (*ctx).queue.raw());
            ffi::FSEventStreamStart(stream.as_ptr()) != 0
        };
        if !started {
            // SAFETY: the stream is scheduled on the queue, so it may be invalidated, then
            // released; it never started, so no callback ran or will run. Then our own count.
            unsafe {
                (*ctx).hub.stop();
                ffi::FSEventStreamInvalidate(stream.as_ptr());
                ffi::FSEventStreamRelease(stream.as_ptr());
                drop(Arc::from_raw(ctx));
            }
            return Err(CannotWatch::StartFailed("FSEventStreamStart".into()));
        }
        Ok(Backend {
            stream,
            ctx,
            _reservation: reservation,
        })
    }

    #[cfg(test)]
    fn ctx(&self) -> &Ctx {
        // SAFETY: the backend's own count keeps the context alive while it exists.
        unsafe { &*self.ctx }
    }

    /// Runs a batch of synthetic events through the same path as the stream's callback, on the
    /// queue.
    #[cfg(test)]
    fn inject(&self, events: Vec<(PathBuf, u32)>) {
        struct Injected {
            ctx: Arc<Ctx>,
            events: Vec<(PathBuf, u32)>,
        }
        extern "C" fn run(raw: *mut c_void) {
            // SAFETY: the box made below, handed over once.
            let injected = unsafe { Box::from_raw(raw as *mut Injected) };
            let Injected { ctx, events } = *injected;
            ctx.guarded(|| {
                let n = events.len();
                ctx.batch(events.iter().map(|(p, f)| (Some(p.as_path()), *f)), n);
            });
        }
        // SAFETY: the backend's count keeps the context alive; this takes one more for the box.
        let ctx = unsafe {
            Arc::increment_strong_count(self.ctx);
            Arc::from_raw(self.ctx)
        };
        let raw = Box::into_raw(Box::new(Injected { ctx, events }));
        // SAFETY: a valid queue; `run` takes the box back exactly once.
        unsafe { ffi::dispatch_async_f(self.ctx().queue.raw(), raw.cast(), run) }
    }

    #[cfg(test)]
    pub(super) fn inject_change(&self, path: &Path) {
        use super::fsevents_flags::{ITEM_IS_FILE, ITEM_MODIFIED};
        self.inject(vec![(path.to_path_buf(), ITEM_MODIFIED | ITEM_IS_FILE)]);
    }

    #[cfg(test)]
    pub(super) fn inject_overflow(&self) {
        use super::fsevents_flags::{KERNEL_DROPPED, MUST_SCAN_SUB_DIRS};
        self.inject(vec![(
            PathBuf::from("/"),
            MUST_SCAN_SUB_DIRS | KERNEL_DROPPED,
        )]);
    }
}

impl Drop for Backend {
    /// Ordering argument (no sink call after this returns):
    /// 1. `stop` sets the stopped mark (sequentially consistent) before anything else.
    /// 2. The stream is stopped and invalidated: FSEvents schedules no new callback.
    /// 3. `dispatch_sync_f` runs an empty item on the serial queue and returns only after every
    ///    item queued before it (callbacks, timers) has finished. Items that run later read the
    ///    stopped mark (set in step 1, before they were dequeued) and return without calling
    ///    the sink: `Hub::deliver` and `Hub::on_timer` check it.
    /// 4. The sink is released; its captured state is dropped here, on the caller's thread.
    ///
    /// Called from inside this watcher's own callback (the sink dropping the watcher), step 3
    /// would wait for itself, so it is skipped: the sink is the callback still running, and the
    /// stopped mark keeps every later item silent. The sink is then dropped with the last count.
    fn drop(&mut self) {
        // SAFETY: the backend's own count keeps the context alive until the end of this function.
        let ctx = unsafe { &*self.ctx };
        ctx.hub.stop();
        let inside = in_callback_of(&ctx.hub);
        // SAFETY: the stream was started in `start` and is stopped, invalidated and released
        // exactly once, here. The barrier runs on the stream's own live queue.
        unsafe {
            ffi::FSEventStreamStop(self.stream.as_ptr());
            ffi::FSEventStreamInvalidate(self.stream.as_ptr());
            if !inside {
                ffi::dispatch_sync_f(ctx.queue.raw(), ptr::null_mut(), barrier);
            }
            ffi::FSEventStreamRelease(self.stream.as_ptr());
        }
        if !inside {
            ctx.hub.release_sink();
        }
        // SAFETY: gives back the count from `Arc::into_raw` in `start`; `ctx` is not used after.
        drop(unsafe { Arc::from_raw(self.ctx) });
    }
}

/// The open-file soft limit of the process.
fn open_file_soft_limit() -> u64 {
    let mut limit = ffi::Rlimit { cur: 0, max: 0 };
    // SAFETY: `limit` is a valid `struct rlimit`.
    if unsafe { ffi::getrlimit(ffi::RLIMIT_NOFILE, &mut limit) } == 0 {
        limit.cur
    } else {
        256
    }
}

/// Checks `path` (see [`check_dir`]) and that it is on a local volume, and returns its real path
/// as FSEvents reports it: symbolic links resolved (`/private/var` for `/var`) and the case of
/// the names as stored on disk (`F_GETPATH`), so reported paths match it on a case-insensitive
/// volume.
pub(super) fn canonical_local_dir(path: &Path) -> Result<PathBuf, CannotWatch> {
    check_dir(path)?;
    let unreadable = || CannotWatch::Unreadable(path.to_path_buf());
    let dir = File::open(path).map_err(|_| unreadable())?;
    let fd = dir.as_raw_fd();
    // SAFETY: `Statfs` holds only integers, so all zeros is a valid value.
    let mut fs: ffi::Statfs = unsafe { std::mem::zeroed() };
    // SAFETY: an open descriptor and a buffer of the right size (checked against the header).
    if unsafe { ffi::fstatfs(fd, &mut fs) } != 0 {
        return Err(unreadable());
    }
    if fs.f_flags & ffi::MNT_LOCAL == 0 {
        return Err(CannotWatch::NotLocal(path.to_path_buf()));
    }
    let mut buf = [0u8; ffi::MAXPATHLEN];
    // SAFETY: `F_GETPATH` writes at most MAXPATHLEN bytes, NUL included, into `buf`.
    if unsafe { ffi::fcntl(fd, ffi::F_GETPATH, buf.as_mut_ptr()) } == -1 {
        return Err(unreadable());
    }
    let len = buf.iter().position(|b| *b == 0).ok_or_else(unreadable)?;
    Ok(PathBuf::from(OsStr::from_bytes(&buf[..len])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_declared_structs_match_the_sdk_headers() {
        assert_eq!(std::mem::size_of::<ffi::Statfs>(), 2168);
        assert_eq!(std::mem::offset_of!(ffi::Statfs, f_flags), 64);
        assert_eq!(std::mem::size_of::<ffi::FSEventStreamContext>(), 40);
    }

    #[test]
    fn the_real_path_resolves_links_and_case() {
        let tmp = std::env::temp_dir();
        let real = canonical_local_dir(&tmp).unwrap();
        assert_eq!(real, std::fs::canonicalize(&tmp).unwrap());
        // `/tmp` is a link to `/private/tmp`.
        assert_eq!(
            canonical_local_dir(Path::new("/tmp")).unwrap(),
            Path::new("/private/tmp")
        );
    }
}
