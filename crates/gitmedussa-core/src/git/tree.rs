//! Stopping `git` together with anything it started.
//!
//! Killing only the `git` process is not enough: Git for Windows' `cmd\git.exe` is a wrapper that
//! starts the real `git.exe` and waits for it, and killing the wrapper leaves the real one
//! running. So each run gets its own group, and stopping a run stops the whole group:
//!
//! - macOS: `git` leads a new process group (`process_group(0)`), and the group is sent `SIGKILL`.
//! - Windows: `git` is put into a new job object right after it starts, with
//!   `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; the job is terminated to stop it, and closing the job
//!   handle (when the run is dropped, or if gitMedussa itself ends) stops whatever is left. A
//!   process the wrapper starts in the microseconds before the assignment would escape the job;
//!   the wrapper takes milliseconds to get that far.
//!
//! This is the only unsafe code in the engine: three system calls on each platform, declared
//! here rather than pulling in a bindings crate.

use std::process::{Child, Command};

/// The group a run's processes belong to. Created before the spawn, joined right after.
pub(crate) struct ProcessTree {
    #[cfg(windows)]
    job: Option<windows::Job>,
    #[cfg(unix)]
    pgid: Option<i32>,
}

impl ProcessTree {
    /// Prepares `cmd` so that the child starts its own group (macOS) and creates the job
    /// (Windows).
    pub(crate) fn prepare(cmd: &mut Command) -> ProcessTree {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
            ProcessTree { pgid: None }
        }
        #[cfg(windows)]
        {
            let _ = cmd;
            ProcessTree {
                job: windows::Job::new(),
            }
        }
    }

    /// Records the started child as the group's leader (macOS) or puts it into the job (Windows).
    pub(crate) fn adopt(&mut self, child: &Child) {
        #[cfg(unix)]
        {
            self.pgid = i32::try_from(child.id()).ok();
        }
        #[cfg(windows)]
        {
            if let Some(job) = &self.job {
                if !job.assign(child) {
                    self.job = None;
                }
            }
        }
    }

    /// Stops every process of the group. Harmless when they have all ended.
    pub(crate) fn kill(&self) {
        #[cfg(unix)]
        if let Some(pgid) = self.pgid {
            unix::kill_group(pgid);
        }
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate();
        }
    }
}

#[cfg(unix)]
mod unix {
    const SIGKILL: i32 = 9;

    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }

    /// Sends `SIGKILL` to the process group `pgid`. A group that no longer exists is fine.
    pub(super) fn kill_group(pgid: i32) {
        if pgid <= 1 {
            return; // never signal "every process" or init
        }
        // SAFETY: `kill` takes two integers and touches no memory of ours. A negative pid names
        // the process group; the group id is the pid of a child we started in its own group and
        // have not reaped yet, so it cannot have been reused by an unrelated group.
        unsafe {
            kill(-pgid, SIGKILL);
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    type Handle = *mut c_void;

    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: i32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimitInformation {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimitInformation {
        basic: BasicLimitInformation,
        io: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *mut c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(job: Handle, class: i32, info: *mut c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn TerminateJobObject(job: Handle, exit_code: u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    /// A job object that kills its processes when it is terminated or its handle is closed.
    pub(super) struct Job(Handle);

    // SAFETY: a job handle is a kernel handle; the job calls used here may be made from any
    // thread.
    unsafe impl Send for Job {}
    // SAFETY: as above; `terminate` and `assign` do not mutate anything on our side.
    unsafe impl Sync for Job {}

    impl Job {
        /// A new anonymous job with kill-on-close, or `None` if the system refuses.
        pub(super) fn new() -> Option<Job> {
            // SAFETY: null attributes and a null name are allowed; the result is checked.
            let handle = unsafe { CreateJobObjectW(std::ptr::null_mut(), std::ptr::null()) };
            if handle.is_null() {
                return None;
            }
            let job = Job(handle);
            let mut info = ExtendedLimitInformation::default();
            info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: `info` is a live, correctly laid out JOBOBJECT_EXTENDED_LIMIT_INFORMATION
            // and its size is passed with it.
            let ok = unsafe {
                SetInformationJobObject(
                    job.0,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                    (&mut info as *mut ExtendedLimitInformation).cast(),
                    std::mem::size_of::<ExtendedLimitInformation>() as u32,
                )
            };
            (ok != 0).then_some(job)
        }

        /// Puts `child` into the job; false if the system refuses.
        pub(super) fn assign(&self, child: &Child) -> bool {
            // SAFETY: both handles are open: the job is ours, the child's handle lives as long as
            // `child`.
            unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle().cast()) != 0 }
        }

        /// Ends every process in the job.
        pub(super) fn terminate(&self) {
            // SAFETY: the job handle is open until `drop`.
            unsafe {
                TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is open and closed exactly once, here.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}
