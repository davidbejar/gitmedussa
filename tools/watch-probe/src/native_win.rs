//! Native Windows watcher: one `ReadDirectoryChangesW` call on the root, recursive, on one thread.
//!
//! One directory handle for the whole tree (not one per folder). The call is overlapped and the
//! thread waits on an event. The buffer is 64 KiB, the largest size that also works on network
//! drives. An overflow (zero bytes returned, or `ERROR_NOTIFY_ENUM_DIR`) counts as a rescan.
//! Not run on this machine: it is compiled for the Windows targets and self-checked in CI.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_NOTIFY_ENUM_DIR, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadDirectoryChangesW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED,
    FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_CREATION,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FILE_NOTIFY_INFORMATION, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
use windows_sys::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};

use crate::COUNTERS;

const BUFFER_BYTES: usize = 64 * 1024;

pub fn start(root: &Path, _latency_ms: u64) -> Result<(), String> {
    let wide: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: valid NUL-terminated path; the handle is owned by the thread started below.
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(format!(
            "CreateFileW failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    let handle = handle as usize;
    std::thread::Builder::new()
        .name("watch".into())
        .spawn(move || run(handle as _))
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn run(handle: windows_sys::Win32::Foundation::HANDLE) {
    // The buffer must be DWORD aligned.
    let mut buffer = vec![0u32; BUFFER_BYTES / 4];
    // SAFETY: an auto-reset event for the overlapped call; closed when the loop ends.
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_ATTRIBUTES
        | FILE_NOTIFY_CHANGE_SIZE
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_CREATION;
    loop {
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = event;
        let mut bytes = 0u32;
        // SAFETY: the buffer and the overlapped struct live until the call completes below.
        let ok = unsafe {
            ReadDirectoryChangesW(
                handle,
                buffer.as_mut_ptr().cast(),
                BUFFER_BYTES as u32,
                1, // recursive
                filter,
                std::ptr::null_mut(),
                &mut overlapped,
                None,
            )
        };
        if ok == 0 {
            COUNTERS.errors.fetch_add(1, Ordering::Relaxed);
            break;
        }
        // SAFETY: waits for the call just started.
        let done = unsafe {
            WaitForSingleObject(event, INFINITE);
            GetOverlappedResult(handle, &overlapped, &mut bytes, 0)
        };
        if done == 0 {
            // ERROR_NOTIFY_ENUM_DIR means the buffer overflowed and details were dropped.
            if unsafe { GetLastError() } == ERROR_NOTIFY_ENUM_DIR {
                COUNTERS.rescans.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            COUNTERS.errors.fetch_add(1, Ordering::Relaxed);
            break;
        }
        if bytes == 0 {
            // A successful completion with zero bytes is also an overflow.
            COUNTERS.rescans.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let mut offset = 0usize;
        loop {
            // SAFETY: Windows wrote a chain of FILE_NOTIFY_INFORMATION records into the buffer.
            let record = unsafe {
                &*(buffer.as_ptr().cast::<u8>().add(offset) as *const FILE_NOTIFY_INFORMATION)
            };
            COUNTERS.events.fetch_add(1, Ordering::Relaxed);
            if record.NextEntryOffset == 0 {
                break;
            }
            offset += record.NextEntryOffset as usize;
        }
    }
    // SAFETY: both handles belong to this thread.
    unsafe {
        CloseHandle(event);
        CloseHandle(handle);
    }
}
