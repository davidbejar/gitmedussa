//! The probe's global allocator: counts the live heap, and routes some allocations by the
//! option under test (`ALLOC=` in the environment, read once by [`init`]):
//!
//! - `system`: the system allocator (the product's).
//! - `zone`: allocations "in scope" go to one long-lived macOS malloc zone of their own.
//! - `zone-destroy`: allocations in scope go to a fresh zone per job, destroyed after the job when
//!   nothing in it is alive any more.
//! - `arena`: allocations in scope go to a bump arena (one `mmap` reservation per job), unmapped
//!   after the job when nothing in it is alive any more.
//! - `mmap`: every allocation of `MMAP_MIN` bytes or more (default 128 KiB), on any thread, is its
//!   own `mmap`, returned with `munmap` when freed.
//! - with the `mimalloc` feature: mimalloc instead of the system allocator.
//!
//! "In scope" is a thread whose name is one of the loader's or the details worker's (see
//! [`SCOPED_THREADS`]), or a thread inside [`scoped`]. A thread's name is read once, without
//! allocating.

use std::alloc::{GlobalAlloc, Layout};
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicPtr, AtomicU8, AtomicUsize, Ordering::Relaxed};

#[cfg(feature = "mimalloc")]
static INNER: mimalloc::MiMalloc = mimalloc::MiMalloc;
#[cfg(not(feature = "mimalloc"))]
static INNER: std::alloc::System = std::alloc::System;

pub const SYSTEM: u8 = 0;
pub const ZONE: u8 = 1;
pub const ZONE_DESTROY: u8 = 2;
pub const ARENA: u8 = 3;
pub const MMAP: u8 = 4;
/// One long-lived zone, like `zone`, that only the refresh loads use (the first load and the
/// store stay in the default zone).
pub const ZONE_REFRESH: u8 = 5;

/// Only allocations of this many bytes or more go to a zone or an arena (`ROUTE_MIN`, default
/// 16 KiB): small blocks made on the loader's threads can outlive the job.
static ROUTE_MIN: AtomicUsize = AtomicUsize::new(16 * 1024);

pub static MODE: AtomicU8 = AtomicU8::new(SYSTEM);
static MMAP_MIN: AtomicUsize = AtomicUsize::new(128 * 1024);

/// The zone allocations in scope go to, or null for the default zone.
pub static CURRENT_ZONE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

pub static LIVE: AtomicIsize = AtomicIsize::new(0);
pub static PEAK: AtomicIsize = AtomicIsize::new(0);
/// Bytes asked for in scope since the last reset (allocations and the new size of reallocations).
pub static SCOPED_ASKED: AtomicUsize = AtomicUsize::new(0);
pub static SCOPED_LIVE: AtomicIsize = AtomicIsize::new(0);

/// The threads whose allocations are in scope: the history loader's and the details worker's.
pub const SCOPED_THREADS: &[&[u8]] = &[
    b"gitmedussa-loader",
    b"gitmedussa-refs",
    b"git-stderr",
    b"git-input",
    b"commit-details",
    b"file-content",
    b"file-diff-compute",
];

extern "C" {
    pub fn malloc_create_zone(start_size: usize, flags: u32) -> *mut c_void;
    pub fn malloc_destroy_zone(zone: *mut c_void);
    pub fn malloc_set_zone_name(zone: *mut c_void, name: *const u8);
    pub fn malloc_zone_malloc(zone: *mut c_void, size: usize) -> *mut c_void;
    pub fn malloc_zone_memalign(zone: *mut c_void, align: usize, size: usize) -> *mut c_void;
    pub fn malloc_zone_pressure_relief(zone: *mut c_void, goal: usize) -> usize;
    pub fn malloc_zone_statistics(zone: *mut c_void, stats: *mut MallocStats);
    fn pthread_self() -> usize;
    fn pthread_getname_np(thread: usize, name: *mut u8, len: usize) -> i32;
    fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, off: i64)
        -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> i32;
}

#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
pub struct MallocStats {
    pub blocks_in_use: u32,
    pub size_in_use: usize,
    pub max_size_in_use: usize,
    pub size_allocated: usize,
}

const PROT_RW: i32 = 1 | 2;
const MAP_PRIVATE_ANON: i32 = 0x0002 | 0x1000;
const PAGE: usize = 16 * 1024;

fn round_page(n: usize) -> usize {
    (n + PAGE - 1) & !(PAGE - 1)
}

thread_local! {
    /// 0 not known yet, 1 in scope, 2 not in scope.
    static SCOPE: Cell<u8> = const { Cell::new(0) };
}

fn thread_in_scope() -> bool {
    SCOPE
        .try_with(|s| match s.get() {
            1 => true,
            2 => false,
            _ => {
                let mut buf = [0u8; 64];
                // SAFETY: the buffer is 64 bytes and the call writes a NUL-terminated name in it.
                unsafe { pthread_getname_np(pthread_self(), buf.as_mut_ptr(), buf.len()) };
                let len = buf.iter().position(|&b| b == 0).unwrap_or(0);
                if len == 0 {
                    return false; // not named yet: ask again next time
                }
                let name = &buf[..len];
                let yes = SCOPED_THREADS.iter().any(|t| name.starts_with(t));
                s.set(if yes { 1 } else { 2 });
                yes
            }
        })
        .unwrap_or(false)
}

/// Runs `f` with this thread's allocations in scope.
pub fn scoped<T>(f: impl FnOnce() -> T) -> T {
    let before = SCOPE.with(|s| s.replace(1));
    let out = f();
    SCOPE.with(|s| s.set(before));
    out
}

pub fn init() {
    let mode = match std::env::var("ALLOC").as_deref() {
        Ok("zone") => ZONE,
        Ok("zone-destroy") => ZONE_DESTROY,
        Ok("arena") => ARENA,
        Ok("mmap") => MMAP,
        Ok("zone-refresh") => ZONE_REFRESH,
        _ => SYSTEM,
    };
    if cfg!(feature = "mimalloc") && mode != SYSTEM {
        panic!("the zone, arena and mmap options go with the system allocator only");
    }
    if let Some(n) = std::env::var("ROUTE_MIN").ok().and_then(|s| s.parse().ok()) {
        ROUTE_MIN.store(n, Relaxed);
    }
    if let Some(n) = std::env::var("MMAP_MIN").ok().and_then(|s| s.parse().ok()) {
        MMAP_MIN.store(n, Relaxed);
    }
    MODE.store(mode, Relaxed);
}

pub fn mode_name() -> &'static str {
    if cfg!(feature = "mimalloc") {
        return "mimalloc";
    }
    match MODE.load(Relaxed) {
        ZONE => "zone",
        ZONE_DESTROY => "zone-destroy",
        ARENA => "arena",
        MMAP => "mmap",
        ZONE_REFRESH => "zone-refresh",
        _ => "system",
    }
}

// ---- zones ----------------------------------------------------------------------------------

pub fn new_zone(name: &'static [u8]) -> *mut c_void {
    // SAFETY: plain calls; the name is NUL-terminated and static.
    unsafe {
        let zone = malloc_create_zone(0, 0);
        malloc_set_zone_name(zone, name.as_ptr());
        zone
    }
}

pub fn zone_stats(zone: *mut c_void) -> MallocStats {
    let mut s = MallocStats::default();
    // SAFETY: a null zone means every zone; the struct has the C layout.
    unsafe { malloc_zone_statistics(zone, &mut s) };
    s
}

// ---- arena ----------------------------------------------------------------------------------

const ARENA_RESERVE: usize = 1 << 30;
static ARENA_BASE: AtomicUsize = AtomicUsize::new(0);
static ARENA_NEXT: AtomicUsize = AtomicUsize::new(0);
static ARENA_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// An arena that could not be unmapped (something in it was alive): kept, so frees still find it.
static ARENA_RETIRED: AtomicUsize = AtomicUsize::new(0);
pub static ARENA_LIVE: AtomicIsize = AtomicIsize::new(0);

/// Starts an arena for the next job: one reservation; pages are made only when touched.
pub fn arena_start() {
    // SAFETY: an anonymous private mapping; checked below.
    let p = unsafe {
        mmap(
            std::ptr::null_mut(),
            ARENA_RESERVE,
            PROT_RW,
            MAP_PRIVATE_ANON,
            -1,
            0,
        )
    };
    assert!(p as isize != -1, "mmap of the arena failed");
    ARENA_NEXT.store(p as usize, Relaxed);
    ARENA_LIVE.store(0, Relaxed);
    ARENA_BASE.store(p as usize, Relaxed);
    ARENA_ON.store(true, Relaxed);
}

/// Ends the arena: unmapped when nothing in it is alive. Returns the bytes it had handed out, or
/// `Err(live)` when something in it is still alive (it is then kept, and leaks).
pub fn arena_end() -> Result<usize, isize> {
    let base = ARENA_BASE.load(Relaxed);
    let used = ARENA_NEXT.load(Relaxed) - base;
    let live = ARENA_LIVE.load(Relaxed);
    ARENA_ON.store(false, Relaxed);
    if live != 0 {
        ARENA_RETIRED.store(base, Relaxed);
        ARENA_BASE.store(0, Relaxed);
        return Err(live);
    }
    ARENA_BASE.store(0, Relaxed);
    // SAFETY: the whole reservation made by `arena_start`, with nothing alive in it.
    unsafe { munmap(base as *mut c_void, ARENA_RESERVE) };
    Ok(used)
}

fn in_arena(p: *mut u8) -> bool {
    let p = p as usize;
    [ARENA_BASE.load(Relaxed), ARENA_RETIRED.load(Relaxed)]
        .iter()
        .any(|&base| base != 0 && p >= base && p < base + ARENA_RESERVE)
}

fn arena_alloc(l: Layout) -> *mut u8 {
    let mut cur = ARENA_NEXT.load(Relaxed);
    loop {
        let start = (cur + l.align() - 1) & !(l.align() - 1);
        let end = start + l.size();
        if end > ARENA_BASE.load(Relaxed) + ARENA_RESERVE {
            return std::ptr::null_mut();
        }
        match ARENA_NEXT.compare_exchange_weak(cur, end, Relaxed, Relaxed) {
            Ok(_) => {
                ARENA_LIVE.fetch_add(l.size() as isize, Relaxed);
                return start as *mut u8;
            }
            Err(now) => cur = now,
        }
    }
}

// ---- the allocator --------------------------------------------------------------------------

pub struct Probe;

/// With `SITES_MIN=n`: for each allocation in scope of `n` bytes or more (and each reallocation
/// to that size), prints `SITE <bytes> <frame>`, the first frame of our code, the diff crate or
/// the standard library's I/O and process code, so the bytes can be summed per site.
fn site(size: usize, scoped: bool) {
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    static MIN: AtomicUsize = AtomicUsize::new(usize::MAX);
    let mut min = MIN.load(Relaxed);
    if min == usize::MAX {
        min = 0;
        if !BUSY.with(|b| b.replace(true)) {
            min = std::env::var("SITES_MIN")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            MIN.store(min, Relaxed);
            BUSY.with(|b| b.set(false));
        }
    }
    static ALL: AtomicU8 = AtomicU8::new(2);
    if min == 0 || size < min {
        return;
    }
    if ALL.load(Relaxed) == 2 && !BUSY.with(|b| b.replace(true)) {
        ALL.store(u8::from(std::env::var_os("SITES_ALL").is_some()), Relaxed);
        BUSY.with(|b| b.set(false));
    }
    if (!scoped && ALL.load(Relaxed) != 1) || BUSY.with(|b| b.replace(true)) {
        return;
    }
    let bt = std::backtrace::Backtrace::force_capture().to_string();
    let lines: Vec<&str> = bt.lines().map(str::trim).collect();
    // The first three frames that name our code, the diff crate, or std I/O, process or
    // threads (inlined frames print short names, so the match is on the text anywhere).
    let mut picked: Vec<String> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with("at ") || l.contains("mem_probe::alloc") || l.contains("trace_size") {
            continue;
        }
        let f = l.split_once(": ").map_or(*l, |(_, f)| f);
        let ours = [
            "gitmedussa_core",
            "gix_imara_diff",
            "mem_probe::",
            "std::io::",
            "std::process::",
            "std::sync::mpmc",
            "read_to_end",
            "default_read_to_end",
        ]
        .iter()
        .any(|p| f.contains(p));
        if ours {
            let at = lines
                .get(i + 1)
                .filter(|n| n.starts_with("at "))
                .copied()
                .unwrap_or("");
            let at = at.rsplit('/').next().unwrap_or(at);
            let short: String = f.chars().take(90).collect();
            picked.push(format!("{short} @ {at}"));
            if picked.len() == 3 {
                break;
            }
        }
    }
    let found = if picked.is_empty() {
        "?".to_string()
    } else {
        picked.join(" < ")
    };
    let mut name = [0u8; 64];
    // SAFETY: the buffer is 64 bytes and the call writes a NUL-terminated name in it.
    unsafe { pthread_getname_np(pthread_self(), name.as_mut_ptr(), name.len()) };
    let len = name.iter().position(|&b| b == 0).unwrap_or(0);
    let thread = std::str::from_utf8(&name[..len]).unwrap_or("?");
    eprintln!("SITE {size} [{thread}] {found}");
    BUSY.with(|b| b.set(false));
}

/// With `TRACE_SIZE=n`: prints the address and the stack of every allocation of `n` bytes in
/// scope, to name blocks that outlive a job (match the addresses `heap -addresses=all` lists).
fn trace_size(p: *mut u8, size: usize) {
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    static WANT: AtomicUsize = AtomicUsize::new(usize::MAX);
    let mut want = WANT.load(Relaxed);
    if want == usize::MAX {
        want = 0;
        if !BUSY.with(|b| b.replace(true)) {
            want = std::env::var("TRACE_SIZE")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            WANT.store(want, Relaxed);
            BUSY.with(|b| b.set(false));
        }
    }
    if want != size || BUSY.with(|b| b.replace(true)) {
        return;
    }
    let bt = std::backtrace::Backtrace::force_capture().to_string();
    let frames: Vec<&str> = bt
        .lines()
        .filter(|l| !l.trim_start().starts_with("at "))
        .filter(|l| {
            !l.contains("mem_probe::alloc")
                && !l.contains("__rust")
                && !l.contains("std::backtrace")
        })
        .take(8)
        .map(str::trim)
        .collect();
    eprintln!("TRACE {p:p} {size}: {}", frames.join(" | "));
    BUSY.with(|b| b.set(false));
}

/// Allocations in scope per power-of-two size class (count, bytes), with `HIST=1`.
pub static HIST_N: [AtomicUsize; 40] = [const { AtomicUsize::new(0) }; 40];
pub static HIST_B: [AtomicUsize; 40] = [const { AtomicUsize::new(0) }; 40];

fn hist(size: usize) {
    let c = (usize::BITS - size.max(1).leading_zeros()) as usize;
    HIST_N[c].fetch_add(1, Relaxed);
    HIST_B[c].fetch_add(size, Relaxed);
}

/// Prints the classes of 1 KiB and more since the last call, then resets.
pub fn print_hist() {
    for c in 0..40 {
        let (n, b) = (HIST_N[c].swap(0, Relaxed), HIST_B[c].swap(0, Relaxed));
        if n > 0 && c >= 11 {
            println!(
                "    size < 2^{c:<2} ({:>9} B): {n:>7} allocations, {:>8.2} MB",
                1usize << c,
                b as f64 / 1e6
            );
        }
    }
}

fn count(delta: isize, scoped: bool) {
    let now = LIVE.fetch_add(delta, Relaxed) + delta;
    PEAK.fetch_max(now, Relaxed);
    if scoped {
        SCOPED_LIVE.fetch_add(delta, Relaxed);
        if delta > 0 {
            SCOPED_ASKED.fetch_add(delta as usize, Relaxed);
        }
    }
}

impl Probe {
    unsafe fn raw_alloc(&self, l: Layout) -> *mut u8 {
        let mode = MODE.load(Relaxed);
        if mode == MMAP && l.size() >= MMAP_MIN.load(Relaxed) {
            let p = unsafe {
                mmap(
                    std::ptr::null_mut(),
                    round_page(l.size()),
                    PROT_RW,
                    MAP_PRIVATE_ANON,
                    -1,
                    0,
                )
            };
            return if p as isize == -1 {
                std::ptr::null_mut()
            } else {
                p as *mut u8
            };
        }
        let routed = l.size() >= ROUTE_MIN.load(Relaxed);
        if routed
            && (mode == ZONE || mode == ZONE_DESTROY || mode == ZONE_REFRESH)
            && thread_in_scope()
        {
            let zone = CURRENT_ZONE.load(Relaxed);
            if !zone.is_null() {
                return unsafe {
                    if l.align() <= 16 {
                        malloc_zone_malloc(zone, l.size()) as *mut u8
                    } else {
                        malloc_zone_memalign(zone, l.align(), l.size()) as *mut u8
                    }
                };
            }
        }
        if routed && mode == ARENA && ARENA_ON.load(Relaxed) && thread_in_scope() {
            let p = arena_alloc(l);
            if !p.is_null() {
                return p;
            }
        }
        unsafe { INNER.alloc(l) }
    }

    unsafe fn raw_dealloc(&self, p: *mut u8, l: Layout) {
        let mode = MODE.load(Relaxed);
        if mode == MMAP && l.size() >= MMAP_MIN.load(Relaxed) {
            unsafe { munmap(p as *mut c_void, round_page(l.size())) };
            return;
        }
        if mode == ARENA && in_arena(p) {
            ARENA_LIVE.fetch_sub(l.size() as isize, Relaxed);
            return;
        }
        // `free` finds the zone that owns the block, whichever it is.
        unsafe { INNER.dealloc(p, l) }
    }
}

unsafe impl GlobalAlloc for Probe {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let scoped = thread_in_scope();
        let p = unsafe { self.raw_alloc(l) };
        if !p.is_null() {
            count(l.size() as isize, scoped);
            if scoped {
                hist(l.size());
                trace_size(p, l.size());
            }
            site(l.size(), scoped);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count(-(l.size() as isize), thread_in_scope());
        unsafe { self.raw_dealloc(p, l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let mode = MODE.load(Relaxed);
        let min = MMAP_MIN.load(Relaxed);
        let manual = (mode == MMAP && (l.size() >= min || new >= min))
            || (mode == ARENA
                && (in_arena(p)
                    || (ARENA_ON.load(Relaxed)
                        && new >= ROUTE_MIN.load(Relaxed)
                        && thread_in_scope())));
        if manual {
            // SAFETY: the caller's layout with the new size is valid by `realloc`'s contract.
            let nl = unsafe { Layout::from_size_align_unchecked(new, l.align()) };
            let q = unsafe { self.alloc(nl) };
            if !q.is_null() {
                unsafe {
                    std::ptr::copy_nonoverlapping(p, q, l.size().min(new));
                    self.dealloc(p, l);
                }
            }
            return q;
        }
        let scoped = thread_in_scope();
        // libc `realloc` keeps the block in the zone that owns it.
        let q = unsafe { INNER.realloc(p, l, new) };
        if !q.is_null() {
            count(new as isize - l.size() as isize, scoped);
            if scoped {
                hist(new);
            }
            site(new, scoped);
        }
        q
    }
}
