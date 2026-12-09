//! Native macOS watcher: one FSEvents stream delivered on a dispatch queue.
//!
//! No crate is used: the few CoreFoundation and CoreServices functions are declared by hand.
//! There is no thread of ours. libdispatch runs the callback on a worker it owns.

use std::ffi::{c_char, c_void, CString};
use std::path::Path;
use std::sync::atomic::Ordering;

use crate::{Counters, COUNTERS};

type CFTypeRef = *const c_void;
type StreamRef = *mut c_void;

#[repr(C)]
struct StreamContext {
    version: isize,
    info: *mut c_void,
    retain: *const c_void,
    release: *const c_void,
    copy_description: *const c_void,
}

type Callback = extern "C" fn(StreamRef, *mut c_void, usize, *mut c_void, *const u32, *const u64);

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFAllocatorDefault: CFTypeRef;
    static kCFTypeArrayCallBacks: c_void;
    fn CFStringCreateWithBytes(
        alloc: CFTypeRef,
        bytes: *const u8,
        len: isize,
        encoding: u32,
        is_external: u8,
    ) -> CFTypeRef;
    fn CFArrayCreate(
        alloc: CFTypeRef,
        values: *const CFTypeRef,
        count: isize,
        callbacks: *const c_void,
    ) -> CFTypeRef;
    fn CFRelease(value: CFTypeRef);
}

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn FSEventStreamCreate(
        alloc: CFTypeRef,
        callback: Callback,
        context: *const StreamContext,
        paths: CFTypeRef,
        since_when: u64,
        latency: f64,
        flags: u32,
    ) -> StreamRef;
    fn FSEventStreamSetDispatchQueue(stream: StreamRef, queue: *mut c_void);
    fn FSEventStreamStart(stream: StreamRef) -> u8;
}

extern "C" {
    fn dispatch_queue_create(label: *const c_char, attr: *const c_void) -> *mut c_void;
}

const UTF8: u32 = 0x0800_0100;
const SINCE_NOW: u64 = u64::MAX;
// The same three create flags as notify 9.0.0 uses: FileEvents, NoDefer, WatchRoot.
const CREATE_FLAGS: u32 = 0x10 | 0x02 | 0x04;
const MUST_SCAN_SUBDIRS: u32 = 0x1;
const USER_DROPPED: u32 = 0x2;
const KERNEL_DROPPED: u32 = 0x4;

extern "C" fn callback(
    _stream: StreamRef,
    info: *mut c_void,
    count: usize,
    _paths: *mut c_void,
    flags: *const u32,
    _ids: *const u64,
) {
    // SAFETY: `info` is the pointer to the static counters given at creation.
    let counters: &Counters = unsafe { &*(info as *const Counters) };
    counters.events.fetch_add(count as u64, Ordering::Relaxed);
    // SAFETY: FSEvents passes `count` flag values.
    let flags = unsafe { std::slice::from_raw_parts(flags, count) };
    for f in flags {
        if f & (MUST_SCAN_SUBDIRS | USER_DROPPED | KERNEL_DROPPED) != 0 {
            counters.rescans.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Starts watching `root` recursively. The stream lives until the process ends.
pub fn start(root: &Path, latency_ms: u64) -> Result<(), String> {
    let path = root.to_str().ok_or("path is not UTF-8")?;
    let label = CString::new("watch-probe").unwrap();
    // SAFETY: plain calls into CoreFoundation and FSEvents with valid arguments. The context's
    // `info` points at a static, so it outlives the stream.
    unsafe {
        let s = CFStringCreateWithBytes(
            kCFAllocatorDefault,
            path.as_ptr(),
            path.len() as isize,
            UTF8,
            0,
        );
        let array = CFArrayCreate(kCFAllocatorDefault, &s, 1, &kCFTypeArrayCallBacks);
        let ctx = StreamContext {
            version: 0,
            info: &COUNTERS as *const Counters as *mut c_void,
            retain: std::ptr::null(),
            release: std::ptr::null(),
            copy_description: std::ptr::null(),
        };
        let stream = FSEventStreamCreate(
            kCFAllocatorDefault,
            callback,
            &ctx,
            array,
            SINCE_NOW,
            latency_ms as f64 / 1000.0,
            CREATE_FLAGS,
        );
        CFRelease(array);
        CFRelease(s);
        if stream.is_null() {
            return Err("FSEventStreamCreate returned NULL".into());
        }
        FSEventStreamSetDispatchQueue(
            stream,
            dispatch_queue_create(label.as_ptr(), std::ptr::null()),
        );
        if FSEventStreamStart(stream) == 0 {
            return Err("FSEventStreamStart returned false".into());
        }
    }
    Ok(())
}
