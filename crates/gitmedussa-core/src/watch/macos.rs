//! macOS: one FSEvents stream for all the folders of a repository, delivered on a serial dispatch
//! queue. The code owns no thread: libdispatch runs the callback and the timer on a worker it
//! owns, one at a time (the queue is serial).
//!
//! The few CoreFoundation, FSEvents and libdispatch functions are declared by hand, as the
//! watcher comparison measured; every signature and constant is taken from the SDK headers
//! (`FSEvents.h`, `CFString.h`, `CFArray.h`, `dispatch/queue.h`, `dispatch/time.h`,
//! `sys/mount.h`, `sys/fcntl.h`).
//!
//! Flags: `FileEvents` only. No `WatchRoot` (it holds a descriptor per ancestor folder, see
//! `budget.rs`). No `NoDefer`, which the watcher comparison suggested: with it the first event
//! after a quiet spell comes at once instead of after the 50 ms latency. Measured on an Apple
//! Silicon Mac, 15 single writes each, write to signal: median 289 ms without it, 222 ms with
//! it (worst 372 ms and 245 ms). Most of that time is the quiet window ([`super::QUIET`],
//! 200 ms), which is the larger lever; and the flag cannot be driven by a deterministic test.
//! Adding it is one flag, best decided together with the quiet window. Symbolic links are not
//! followed, as Git does not follow them (see the real-file tests).
//!
//! Lifetimes. What the callbacks use lives in [`Ctx`], in an `Arc`. The stream holds one count
//! (FSEvents calls the context's retain at creation and its release when it frees the stream),
//! [`Backend`] holds one, every armed timer holds one, and each stream callback takes one for
//! its own run, so nothing it uses depends on when FSEvents releases the context. The queue is
//! owned by [`Ctx`] and released when the last count goes; libdispatch also keeps a queue alive
//! while it has work items pending or running ("the queue is retained by the system until the
//! block has run to completion", `dispatch_async`).
//!
//! Stopping (see [`Backend`]'s `Drop`): mark the hub stopped, stop and invalidate the stream, and
//! queue its release on its own serial queue, so the stream is freed only after a callback of it
//! that is running has returned. Then release the sink, which waits for a sink call running on
//! the queue. Every callback or timer after that sees the stopped mark and calls nothing.
//!
//! Panics. Each `extern "C"` function catches a panic (`catch_unwind`) and reports the watch
//! lost ([`CannotWatch::Internal`]). That holds in debug and test builds only: the release
//! profile of the workspace sets `panic = "abort"`, so there a panic ends the application. The
//! code on these paths is written not to panic on what the system hands it: paths are compared,
//! never indexed; null pointers and counts are checked before slices are made; time arithmetic
//! saturates or is checked. The sink is the owner's code and must not panic either.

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

use super::budget::{reserve, Reservation, STREAM_BUDGET};
use super::fsevents_flags::event_changes;
use super::hub::{in_callback_of, CallbackScope, Hub};
use super::{check_dir, CannotWatch, Changes, FSEVENTS_LATENCY};

/// Live streams of the process (see `budget.rs`).
static LIVE_STREAMS: AtomicUsize = AtomicUsize::new(0);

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

    pub const UTF8: u32 = 0x0800_0100; // kCFStringEncodingUTF8
    pub const SINCE_NOW: u64 = u64::MAX; // kFSEventStreamEventIdSinceNow
    pub const FLAG_FILE_EVENTS: u32 = 0x0000_0010; // kFSEventStreamCreateFlagFileEvents
    pub const DISPATCH_TIME_NOW: u64 = 0;
    pub const MNT_LOCAL: u32 = 0x0000_1000;
    pub const F_GETPATH: c_int = 50;
    pub const MAXPATHLEN: usize = 1024;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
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
    unsafe extern "C" {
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
    unsafe extern "C" {
        pub fn dispatch_queue_create(label: *const c_char, attr: *const c_void) -> DispatchQueue;
        pub fn dispatch_release(object: *mut c_void);
        pub fn dispatch_after_f(
            when: u64,
            queue: DispatchQueue,
            context: *mut c_void,
            work: extern "C" fn(*mut c_void),
        );
        pub fn dispatch_async_f(
            queue: DispatchQueue,
            context: *mut c_void,
            work: extern "C" fn(*mut c_void),
        );
        pub fn dispatch_time(when: u64, delta: i64) -> u64;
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
    /// is reported lost. Only in debug and test builds: release builds abort on a panic (see the
    /// module notes).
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
    // SAFETY: `info` is the `Arc<Ctx>` pointer given at creation; FSEvents holds a count on it
    // (context retain) while it calls back, so one more can be taken for this run.
    let ctx = unsafe {
        Arc::increment_strong_count(info as *const Ctx);
        Arc::from_raw(info as *const Ctx)
    };
    run_guarded(ctx, |ctx| {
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

/// Runs `f` as the hub's callback (see [`Ctx::guarded`]) and drops the run's count inside the
/// same catch, so even the last count, dropped here, never unwinds into C.
fn run_guarded(ctx: Arc<Ctx>, f: impl FnOnce(&Ctx)) {
    let _ = catch_unwind(AssertUnwindSafe(move || {
        ctx.guarded(|| f(&ctx));
        drop(ctx);
    }));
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
    run_guarded(ctx, |ctx| {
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

/// Frees a stopped and invalidated stream, queued by [`Backend`]'s `Drop` behind any callback
/// of it still running.
extern "C" fn release_stream(stream: *mut c_void) {
    if !stream.is_null() {
        // SAFETY: the stream `Drop` stopped and invalidated, handed over once; its last use.
        unsafe { ffi::FSEventStreamRelease(stream) }
    }
}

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
        let reservation =
            reserve(&LIVE_STREAMS, 1, STREAM_BUDGET).ok_or(CannotWatch::TooManyWatches {
                limit: STREAM_BUDGET,
            })?;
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
                // No WatchRoot: it would hold a descriptor per ancestor folder (`budget.rs`).
                ffi::FLAG_FILE_EVENTS,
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
    pub(super) fn inject(&self, events: Vec<(PathBuf, u32)>) {
        struct Injected {
            ctx: Arc<Ctx>,
            events: Vec<(PathBuf, u32)>,
        }
        extern "C" fn run(raw: *mut c_void) {
            // SAFETY: the box made below, handed over once.
            let injected = unsafe { Box::from_raw(raw as *mut Injected) };
            let Injected { ctx, events } = *injected;
            run_guarded(ctx, |ctx| {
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
    /// No sink call after this returns:
    /// 1. `stop` sets the stopped mark (sequentially consistent) before anything else; every
    ///    callback or timer that reads it later calls nothing.
    /// 2. The stream is stopped and invalidated: FSEvents schedules no new callback. Its release
    ///    is queued on its own serial queue, so it runs after a callback of it that is running,
    ///    and the stream is never freed under FSEvents' own call.
    /// 3. The sink is released. That takes the sink lock, so it waits for a sink call running on
    ///    the queue; after it no call can start (the sink is gone). Its captured state is dropped
    ///    here, on the caller's thread.
    ///
    /// From inside this watcher's own sink, step 3 would wait for itself, so it is skipped: the
    /// sink is the call still running, the stopped mark keeps every later item silent, and the
    /// sink is dropped with the last count. Work already running on the queue may finish after
    /// this returns; it holds its own count and calls nothing.
    fn drop(&mut self) {
        // SAFETY: the backend's own count keeps the context alive until the end of this function.
        let ctx = unsafe { &*self.ctx };
        ctx.hub.stop();
        // SAFETY: the stream was started in `start` and is stopped and invalidated here, once;
        // its release is handed to the queue (alive: our count) exactly once.
        unsafe {
            ffi::FSEventStreamStop(self.stream.as_ptr());
            ffi::FSEventStreamInvalidate(self.stream.as_ptr());
            ffi::dispatch_async_f(ctx.queue.raw(), self.stream.as_ptr(), release_stream);
        }
        if !in_callback_of(&ctx.hub) {
            ctx.hub.release_sink();
        }
        // SAFETY: gives back the count from `Arc::into_raw` in `start`; `ctx` is not used after.
        drop(unsafe { Arc::from_raw(self.ctx) });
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
