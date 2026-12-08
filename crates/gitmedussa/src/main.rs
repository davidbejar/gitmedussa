// A release build on Windows is a GUI program: it must not open a console window.
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::process::ExitCode;

#[cfg(target_os = "macos")]
mod scratch_mmap {
    //! SCRATCH (memory investigation, never merged): with `MEMPROBE_MMAP_MIN=<bytes>` in the
    //! environment, every Rust allocation of that size or more is its own `mmap`, given back with
    //! `munmap` when freed. Without the variable the system allocator is used as before.
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    extern "C" {
        fn mmap(
            a: *mut c_void,
            len: usize,
            prot: i32,
            flags: i32,
            fd: i32,
            off: i64,
        ) -> *mut c_void;
        fn munmap(a: *mut c_void, len: usize) -> i32;
        fn getenv(name: *const std::ffi::c_char) -> *const u8;
    }

    /// 0: not read yet; usize::MAX: off.
    static MIN: AtomicUsize = AtomicUsize::new(0);
    const PAGE: usize = 16 * 1024;

    fn min() -> usize {
        let m = MIN.load(Relaxed);
        if m != 0 {
            return m;
        }
        // SAFETY: a NUL-terminated name; the value, if any, is a NUL-terminated C string.
        let v = unsafe { getenv(c"MEMPROBE_MMAP_MIN".as_ptr()) };
        let mut n = usize::MAX;
        if !v.is_null() {
            let mut x = 0usize;
            let mut p = v;
            // SAFETY: reads up to the NUL of the C string.
            while let d @ b'0'..=b'9' = unsafe { *p } {
                x = x * 10 + (d - b'0') as usize;
                p = unsafe { p.add(1) };
            }
            if x > 0 {
                n = x;
            }
        }
        MIN.store(n, Relaxed);
        n
    }

    fn pages(n: usize) -> usize {
        (n + PAGE - 1) & !(PAGE - 1)
    }

    pub struct Scratch;

    unsafe impl GlobalAlloc for Scratch {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            if l.size() >= min() && l.align() <= PAGE {
                let p = unsafe { mmap(std::ptr::null_mut(), pages(l.size()), 3, 0x1002, -1, 0) };
                return if p as isize == -1 {
                    std::ptr::null_mut()
                } else {
                    p.cast()
                };
            }
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            if l.size() >= min() && l.align() <= PAGE {
                unsafe { munmap(p.cast(), pages(l.size())) };
                return;
            }
            unsafe { System.dealloc(p, l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
            let m = min();
            if l.size() < m && new < m {
                return unsafe { System.realloc(p, l, new) };
            }
            let nl = unsafe { Layout::from_size_align_unchecked(new, l.align()) };
            let q = unsafe { self.alloc(nl) };
            if !q.is_null() {
                unsafe {
                    std::ptr::copy_nonoverlapping(p, q, l.size().min(new));
                    self.dealloc(p, l);
                }
            }
            q
        }
    }

    #[global_allocator]
    static ALLOCATOR: Scratch = Scratch;
}

fn main() -> ExitCode {
    // First statement: the bench modes time start-up from here.
    let t0 = std::time::Instant::now();
    gitmedussa::run(t0, std::env::args_os().skip(1))
}
