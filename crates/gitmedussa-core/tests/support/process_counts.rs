//! Counts of the test process's open handles (descriptors on Unix) and threads, for the tests that
//! start and stop watchers many times. Included with `#[path]`. Per process: the test binary that
//! uses it must hold one test, or other tests' watchers would change the counts.
#![allow(dead_code)]

#[derive(Debug)]
pub struct Counts {
    /// Open file descriptors (Unix) or handles (Windows).
    pub handles: usize,
    /// Threads, where the platform lets a test count them.
    pub threads: Option<usize>,
}

impl Counts {
    /// Equal or lower, with a slack for system pool workers that come and go, and of a few
    /// handles for what the system opens lazily (a real leak is a thousand). The thread slack is
    /// wide because the system's pool grows with the machine's load and its workers stay (six
    /// more were seen on a busy Mac), and below the twenty that one thread left behind by each
    /// batch of watchers would add.
    pub fn within(&self, base: &Counts) -> bool {
        self.handles <= base.handles + 8
            && match (self.threads, base.threads) {
                (Some(now), Some(base)) => now <= base + 16,
                _ => true,
            }
    }
}

#[cfg(target_os = "macos")]
pub fn counts() -> Counts {
    let handles = std::fs::read_dir("/dev/fd").unwrap().count();
    let out = std::process::Command::new("ps")
        .args(["-M", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    // A header line, then one line per thread.
    let threads = String::from_utf8_lossy(&out.stdout).lines().count() - 1;
    Counts {
        handles,
        threads: Some(threads),
    }
}

#[cfg(windows)]
pub fn counts() -> Counts {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
    let mut n = 0u32;
    // SAFETY: the pseudo handle of the current process needs no closing, and `n` is a valid
    // place for the count.
    let ok = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut n) };
    assert_ne!(ok, 0, "GetProcessHandleCount failed");
    // A thread of ours that did not end would keep its directory and event handles open, so the
    // handle count also catches a leaked thread.
    Counts {
        handles: n as usize,
        threads: None,
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn counts() -> Counts {
    Counts {
        handles: 0,
        threads: None,
    }
}
