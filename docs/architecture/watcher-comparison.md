# Watcher comparison: the `notify` crate or our own calls to the operating system

Iteration 3, package 3. Date: 2026-12-06. Picked by measurement under the maintainer's rule of
2026-12-06 ("you measure, you pick, you report"). The pick rule is the roadmap's PROPOSAL: lower
idle memory wins; within 1 MB, the option with fewer dependencies wins.

## Result

**Our own thin calls win, by the tie-break.** On the benchmark repository `notify` 9.0.0 costs about
0.5 MB more physical footprint than the native calls (2.2 MB against 1.7 MB, three runs each, all
three runs agreeing within 0.05 MB). That is inside the 1 MB band, so the rule goes to the option
with fewer dependencies: the native calls need no new crate on either platform, `notify` needs 4
new crates on macOS and 3 on Windows. The other figures point the same way and were not part of the
rule: `notify` adds 3 threads (native adds 1), which is more than the brief's limit of one added
thread, and it makes about 14 context switches a second while nothing changes (native: none in 20
seconds). Native is also the lower of the two on memory, so the pick does not depend on how the 1
MB band is read.

What this costs, stated plainly, and left to the maintainer: the product then owns a small amount
of `unsafe` FFI (about 100 lines on macOS), and the Windows code could not be run on this machine.
It compiles for x64 and ARM64 and its self-check passed on both Windows runners in CI (see
"Windows" below), but nothing beyond one created file has been tried on Windows. `notify` is the
more mature path on Windows. If the
maintainer prefers that risk trade, `notify` costs about 0.5 MB of the 100 MB gate and nothing else
that matters; the pick is not forced by the figures.

## Method

- A throwaway probe, [`tools/watch-probe/`](https://github.com/davidbejar/gitmedussa/tree/main/tools/watch-probe), its own cargo package outside
  the product workspace (the product's `Cargo.lock` is unchanged). Each backend is a separate
  release binary built with the product's release profile (fat LTO, one codegen unit, panic abort,
  stripped): `baseline` (watches nothing), `notify` (`notify` 9.0.0, default features, the
  recommended watcher) and `native` (FSEvents on macOS; `ReadDirectoryChangesW` on Windows).
- Three modes per binary: `linked` (the backend is linked in but no watcher is started, which is
  the delta that matters because the product already loads CoreFoundation through GPUI) and `watch`
  (a recursive watch on one folder, handlers only count events). All figures below for `watch` are
  read against `linked`.
- Both macOS backends use the same stream flags (FileEvents, NoDefer, WatchRoot) and the same
  latency. Main runs use latency 0 (the `notify` default). One more run of each uses 50 ms.
- Native macOS: one `FSEventStreamCreate` stream delivered on a dispatch queue
  (`FSEventStreamSetDispatchQueue`), so the code owns no thread. The few CoreFoundation and
  CoreServices functions are declared by hand, no crate.
- Machine: the maintainer's Mac (Apple Silicon, macOS 27). Other agents were compiling at the
  same time (load average about 9), so processor and timing figures are indicative. Memory and
  thread figures do not depend on load and are the deciding ones.
- Memory: physical footprint from `footprint` (the metric of the 100 MB gate; its resolution is
  1 KB), resident size from `ps`, threads from `ps -M`. Three fresh launches per configuration,
  started together, sampled at about 3 s and at about 55 s after start (the sampling itself takes
  a few seconds), in runs of 60 s. Peak
  footprint, instructions and cycles come from `/usr/bin/time -l` over the whole 60 s.
- Data: the synthetic 100,000-commit benchmark repository, watched read-only (never written to).
  It is a small working tree (26 folders, 45 MB, mostly `.git`). To check that the tree size does
  not matter, the idle run was repeated on a throwaway tree of 5,060 folders and 50,018 files.
  The burst test used a throwaway repository of its own.

## Idle figures (benchmark repository, 60 s)

Physical footprint in KB, at about 3 s and at about 55 s, three runs each (run 1, 2, 3):

| Configuration | Footprint at 3 s | Footprint at 55 s | Resident (KB) at 55 s | Threads |
|---|---|---|---|---|
| baseline (no backend) | 1152, 1152, 1152 | 1152, 1152, 1152 | 976, 976, 976 | 1 |
| notify, linked only | 1664, 1664, 1648 | 1664, 1664, 1648 | 4384, 4384, 4448 | 1 |
| notify, watching (0 ms) | 2144, 2128, 2112 | 2208, 2208, 2192 | 5696, 5712, 5824 | 4 |
| notify, watching (50 ms) | 2128, 2112, 2144 | 2208, 2176, 2224 | 5680, 5712, 5648 | 4 (one run 5) |
| native, linked only | 1648, 1648, 1648 | 1648, 1648, 1648 | 4352, 4352, 4352 | 1 |
| native, watching (0 ms) | 1680, 1680, 1680 | 1680, 1680, 1680 | 4384, 4736, 4416 | 2 |
| native, watching (50 ms) | 1680, 1680, 1680 | 1680, 1680, 1664 | 4384, 4384, 4384 | 2 |

What watching adds, at 55 s: `notify` about 0.55 MB (2200 against 1660 KB) and 3 threads; native
about 0.03 MB (1680 against 1648 KB) and 1 thread. The `notify` footprint also creeps up by about
0.06 MB between 3 s and 55 s; native does not move. Difference between the two watching options:
about 0.5 MB, inside the 1 MB band.

Large working tree (5,060 folders, 50,018 files), footprint at the late sample, 40 s runs, three
runs each:
`notify` 2192, 2192, 2176 KB; native 1728, 1712, 1680 KB. The same as on the small tree: the cost
does not grow with the number of folders, for either option, as expected from one FSEvents stream
and one directory handle.

Processor, over 60 idle seconds (`/usr/bin/time -l`; user and system time both read 0.00 to 0.01 s,
too coarse, so instructions and cycles are given). Three runs each:

| Configuration | Instructions retired | Cycles elapsed | Peak footprint (KB) |
|---|---|---|---|
| baseline | 16.0M, 15.9M, 15.8M | 7.9M, 8.6M, 7.8M | 1168 |
| notify, linked only | 30.3M, 28.9M, 28.8M | 15.4M, 14.4M, 12.2M | 1728, 1728, 1712 |
| notify, watching (0 ms) | 57.2M, 56.3M, 55.7M | 51.0M, 48.6M, 46.6M | 2272, 2272, 2256 |
| native, linked only | 28.7M, 28.6M, 27.5M | 13.0M, 14.3M, 13.2M | 1712 |
| native, watching (0 ms) | 29.7M, 29.9M, 29.8M | 13.7M, 13.6M, 12.5M | 1744 |

Watching costs `notify` about 27M instructions and 35M cycles in a minute (about 0.02% of one
core at 3 GHz); native costs about 1M and 0.5M, which is start-up. Neither is a processor problem.
Wake-ups matter more for battery and for "no processor time when nothing changes". Context
switches counted by `top` in a 20 s idle window, one run each: `notify` 277 (about 14 a second),
native 0, native linked only 0. The `notify` thread rechecks its stop flag every 0.5 s
(`RUNLOOP_STOP_RECHECK_SECONDS` in `fsevent.rs`), which accounts for 2 a second; the rest was not
traced. Per-process "idle wake-ups" (`IDLEW` in `top`) read 0 for both in the windows sampled.

## Burst: 10,000 files created, then deleted, in an untracked folder

All four configurations watched the same throwaway repository at once while a separate process made
and deleted 10,000 files (20,000 operations, about 1.7 s). Handlers only count. Three runs each.
Event counts are not comparable one to one: `notify` emits one event per flag per path, FSEvents
coalesces. Cycles are for the whole 25 s process, idle part included (the idle floors over 60 s
are in the table above).

| Configuration | Events delivered | Rescan notices | Errors | Peak footprint (KB) | Cycles |
|---|---|---|---|---|---|
| notify, 0 ms | 38238, 36080, 37824 | 11, 11, 10 | 0 | 2432, 2448, 2448 | 247M, 223M, 262M |
| native, 0 ms | 16802, 15216, 16474 | 14, 13, 11 | 0 | 1936, 1904, 1920 | 155M, 138M, 156M |
| notify, 50 ms | 35127, 32884, 34987 | 14, 12, 10 | 0 | 2416, 2384, 2384 | 134M, 117M, 128M |
| native, 50 ms | 14582, 13338, 14585 | 12, 11, 10 | 0 | 1872, 1824, 1856 | 64M, 52M, 57M |

Both options received "you may have missed events" notices (10 to 14 per burst), so a burst of
this size does trigger them. Neither grew in memory (peaks are
about 0.2 to 0.3 MB over idle). The product must treat a rescan notice as "refresh everything".

## Dependencies and binary size

Release binary of the probe (stripped, product profile). Baseline 432,552 bytes.

| Backend | Binary | Added size | Crates (macOS) | New to the product (macOS) | Crates (Windows) | New to the product (Windows) |
|---|---|---|---|---|---|---|
| native | 435,112 | +2,560 bytes | 0 | 0 | 2 (`windows-sys`, `windows-link`) | 0 |
| notify 9.0.0 | 549,640 | +117,088 bytes (114 KiB) | 10 | 4 | 11 | 3 |

`notify` on macOS pulls: `notify`, `notify-types`, `bitflags`, `libc`, `log`,
`objc2-core-foundation`, `objc2-core-services`, `same-file`, `walkdir`, `xxhash-rust`. On Windows:
`notify`, `notify-types`, `bitflags`, `libc`, `log`, `same-file`, `walkdir`, `winapi-util`,
`windows-sys`, `windows-link`, `xxhash-rust`. Read against the product's root `Cargo.lock` (name
and version), the ones not already there are `notify`, `notify-types`, `xxhash-rust` and, on macOS
only, `objc2-core-services`. All the others are already in the product's tree through GPUI (the
same versions, except that features may differ). The native Windows option needs `windows-sys` with
five features (`Win32_Foundation`, `Win32_Security`, `Win32_Storage_FileSystem`,
`Win32_System_IO`, `Win32_System_Threading`; the product's own lock already has `windows-sys`
0.61.2). Native macOS needs no crate.

Licences, from `cargo tree -f '{p} [{l}]'`: `notify` CC0-1.0 (public-domain dedication; the FSF
lists CC0 as compatible with the GPL; the product is GPL-3.0-only); `notify-types`, `bitflags`,
`libc`, `log`, `windows-sys`, `windows-link`: MIT OR Apache-2.0; `objc2-core-foundation` and
`objc2-core-services`: Zlib OR Apache-2.0 OR MIT; `same-file`, `walkdir`, `winapi-util`:
Unlicense or MIT; `xxhash-rust`: BSL-1.0 (Boost, permissive). All are compatible with a
GPL-3.0-only product. Not legal advice.

## Facts from documentation and source

Sources: `notify` 9.0.0 (`src/fsevent.rs`, `src/windows.rs`, `src/config.rs`, `src/lib.rs`, read
from the crate sources), Apple's FSEvents Programming Guide and the SDK header `FSEvents.h`,
Microsoft's `ReadDirectoryChangesW` page
(https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw).

### How "you may have missed events" is reported

| | macOS (FSEvents) | Windows (`ReadDirectoryChangesW`) |
|---|---|---|
| Signal | An event with `kFSEventStreamEventFlagMustScanSubDirs` (0x1). Apple: "you must recursively rescan the path listed in the event". Also set when an event is dropped; `UserDropped` (0x2) and `KernelDropped` (0x4) say who dropped it and are informational ("it is not necessary to explicitly check for the dropped event flags"). | The call still succeeds, but with zero bytes returned: "the entire contents of the buffer are discarded ... your buffer was too small". Or it fails with `ERROR_NOTIFY_ENUM_DIR`. "You should compute the changes by enumerating the directory or subtree." |
| In `notify` | An `EventKind::Other` event with `Flag::Rescan` (`Event::need_rescan()`); `fsevent.rs` maps the flag, and says whether the user or the kernel dropped it. | `Flag::Rescan` for both cases (`completion_rescan_event` in `windows.rs`). |
| In the native probe | Counted from the flags in the callback (`native_mac.rs`). | Counted for both cases (`native_win.rs`). |

On a rescan notice the product runs a full refresh of the repository. The burst test shows these
notices do occur in practice.

### Watching one folder recursively, and latency

- macOS: one FSEvents stream covers a whole tree, with no file handle per folder. Measured:
  footprint
  does not change between 26 and 5,060 folders. Latency is the `latency` argument of
  `FSEventStreamCreate` (seconds); with `NoDefer` the first event after a quiet period is delivered
  at once and later ones are coalesced within the latency (`config.rs`, `fsevent_latency`, default
  zero in `notify`). FSEvents coalesces, and reports per-file events only with the FileEvents flag.
  `FSEventStreamSetExclusionPaths` can exclude up to 8 directories (`FSEvents.h`), for example
  `.git/objects`.
- Windows: one directory handle for the root with `bWatchSubtree` true, so one handle for the tree
  (`notify` opens one handle per watched root, `windows.rs` `open_directory`). Windows has no
  latency setting; the buffer is the only coalescing and it is lossy when full. Events are
  delivered as they happen, so the product debounces by itself. The buffer is allocated once for
  the life of the handle ("its size does not change during its lifetime"). Both `notify` and the
  native probe use 64 KiB, which Microsoft documents as the largest size that works over the
  network (a larger buffer fails with `ERROR_INVALID_PARAMETER` on a network directory). 
- Threads: `notify` uses one thread on each platform ("notify-rs fsevents loop", "notify-rs windows
  loop") and, as measured, 4 threads in the process on macOS with the FSEvents ones. Native macOS
  has 2 (the process thread plus one more, probably a libdispatch worker); a native Windows
  watcher is one thread.

### When the folder cannot be watched (what the product sees)

Measured on macOS, same results for the two options unless stated:

| Case | `notify` | Native |
|---|---|---|
| Path does not exist | `watch` fails: "No path was found" (`ErrorKind::PathNotFound`). | Starts without error. If the folder is created later, events arrive (measured: 3 events). |
| Folder with mode 000 | Starts without error. | Starts without error. |
| A file instead of a folder | Starts without error. | Starts without error. |

For mode 000 and for a file, only the start result was measured: nothing was changed inside them,
so what they deliver later is not known.

So on macOS neither option reliably says "cannot watch". The product must check by itself before
and after starting: the path exists, is a directory, and `read_dir` on the root and on `.git`
succeeds. If that check fails, show "Automatic refresh is off for this repository. Use Refresh."
Do not rely on the start call.

Network shares (not testable here): The Apple pages read for this say nothing about network
volumes, and reports differ (some say FSEvents does not see changes made from another machine). A
Git mailing-list thread about its file-system monitor (not verified here) suggests Git checks for
remote file systems. Treat a network volume as unwatchable on macOS: `statfs`
flags (`MNT_LOCAL` absent) tell it apart. On Windows, `ReadDirectoryChangesW` "fails with
`ERROR_INVALID_FUNCTION`" if "the network redirector or the target file system does not support"
it, and is documented as supported on SMB 3.0 shares and ReFS; older servers can work or not, and
an overflow is more likely over the network. If the call fails, show the "off" note. If it starts,
the product cannot tell a quiet share from a deaf one, so the activation refresh and the manual
Refresh are the safety net. On Windows, `notify` reports other fatal read errors through its error
callback and ends that watch (`windows.rs`, completion handler); a deleted root gives a Remove
event for the folder.

## Windows

Not measured: no Windows machine here. Windows was assessed from the documentation and the
`notify` source, and the native code was checked as follows. The native Windows watcher
(`native_win.rs`) compiles for both `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`
(`cargo check` here, both backends). A separate workflow, `.github/workflows/watch-probe.yml`,
builds both backends on the two Windows runners and runs the probe's `selfcheck` (watch a temp
folder, make a file, expect an event). It runs only when `tools/watch-probe/` changes, so the
product CI is not lengthened. Result on commit 8ff7d8c: both Windows runners (x64 and ARM64) built
both backends and the self-check passed for both, each seeing 2 events for one created file. That
shows the native calls work on a local NTFS folder; it says nothing about memory, a buffer
overflow or a network drive. The memory and thread figures
for Windows are therefore not known; the Windows memory of either option is a few tens of KB of
user state plus the 64 KiB buffer, from reading the code, not a measurement.

## What package 10 must know

Recommended API shape (the product's own module, one per repository, no `notify` types):

```rust
pub enum WatchSignal {
    /// Something changed under the repository. Paths are relative to the root when known.
    Changed(Vec<PathBuf>),
    /// Events may have been missed (MustScanSubDirs, buffer overflow, root changed).
    MustRefreshAll,
}
pub struct Watcher { /* owns the stream or the handle and the thread */ }
impl Watcher {
    pub fn start(
        root: &Path,
        sink: impl Fn(WatchSignal) + Send + 'static,
    ) -> Result<Watcher, WatchError>;
}
// Dropping the Watcher stops it and waits until no callback is running.
```

Settings and pitfalls:

1. **The handler must only push and return.** Send a signal to the refresh logic (a flag and a
   wake-up, not an unbounded queue). The burst test shows 15,000 to 38,000 events for 20,000 file
   operations; the refresh logic coalesces them (for example 100 to 200 ms of quiet, and a cap).
   Use FSEvents latency of about 50 to 100 ms with NoDefer on macOS; on Windows there is no
   latency, so the debounce does it all.
2. **Paths.** The probe does not read the paths. The product must (macOS: `char**` when the
   `UseCFTypes` flag is not set; Windows: `FILE_NOTIFY_INFORMATION` names, relative to the watched
   root, UTF-16, not NUL terminated). Filter `.git` noise: changes in `.git/objects`,
   `.git/index.lock`, `*.lock` files and `.git/*.tmp` are produced by Git itself, so a refresh must
   not trigger on its own `git` runs. On macOS `FSEventStreamSetExclusionPaths` (at most 8) can
   drop `.git/objects` in the kernel stream.
3. **Canonical root.** FSEvents reports real paths (`/private/var` for `/var`, the on-disk case on
   a case-insensitive volume). Canonicalise the root before comparing.
4. **Stopping.** The probe never stops its watcher (the process ends). The product must:
   `FSEventStreamStop`, `FSEventStreamInvalidate`, `FSEventStreamRelease`, and release the dispatch
   queue, with a guarantee that no callback runs afterwards; on Windows `CancelIo`, wait for the
   pending read to complete (it completes with `ERROR_OPERATION_ABORTED`), then close the handle
   and the event. `notify` documents the same dance in `fsevent.rs` (`stop`, the stop flag) and
   `windows.rs` (semaphore per watch).
5. **One stream per repository, and a limit.** The product has tabs. `notify` refuses past
   `RLIMIT_NOFILE / 12` FSEvents paths in the process, because "over roughly RLIMIT_NOFILE/10 paths
   across all live streams, FSEvents closes fd 0, which this process owns" (`fsevents_path_budget`
   and `reserve_roots` in `fsevent.rs`). The comment calls it a fault of FSEvents itself. We did
   not reproduce it, and we did not check that it also hits native calls, so the native option is
   only assumed to have it too. The soft limit of a process started by launchd is 256 here
   (`launchctl limit maxfiles`), so about 21 paths. That figure is inferred from the `notify`
   source and was not measured; a shell's own limit is far higher, which hides the problem in
   tests. Use one stream per open repository,
   keep the count of open repositories below that budget (read `getrlimit` and refuse more with
   the "Automatic refresh is off" note), and remember that a watch with `notify` stops and restarts
   the stream on every `watch` and `unwatch`; native code that wants one stream for several
   repositories must do the same.
6. **Visibility.** The roadmap's rule (refresh only while the window is visible or active) is a
   product rule, not the watcher's. Keep the watcher running while hidden and only skip the refresh,
   or stop it; both are cheap (about 0.03 MB and no wake-ups when idle).
7. **Root deleted or renamed.** macOS: `kFSEventStreamEventFlagRootChanged` (needs the WatchRoot
   flag, which the probe sets). Windows: a deleted root makes the read fail with
   `ERROR_ACCESS_DENIED`; a renamed or moved root is not reported at all (the handle follows the
   folder to its new name and the read goes on). Treat a deletion as "off" and re-check the
   repository. A rename can only be found by asking `still_valid()` on each window return and at
   the start of each refresh, and by checking whether the path still leads anywhere (decision of
   2026-12-08, item 18).
8. **Windows specifics.** Use `FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED`, share mode
   read, write and delete (otherwise the watch blocks deleting the folder), a DWORD-aligned buffer,
   and re-arm the read before handling the results (the system keeps collecting changes in the
   buffer between calls, but copying the records out, re-arming and then processing keeps the
   buffer from filling while the product works). A short name (8.3) can be reported if the
   folder was opened with it. Rename arrives as two records (old name, new name). Notification
   filter used here: file name, directory name, attributes, size, last write, creation. Do not add
   last-access; it makes every read an event.
9. **Symlinks.** Not tested. A repository whose working folder contains symlinks to folders
   elsewhere may not report changes behind them. Package 10 should test one.
10. **Test with real files** on the three platforms as the roadmap says; the injected-event tests
    cover the logic. The probe's `selfcheck` is the model for a real-file test.
11. **Undecided here.** FSEvents history (replaying events since an event id, so changes while the
    app is closed are known) is not used. The probe starts "since now". It would give a cheap
    answer to "did this repository change while we were away" but is out of this package.

## Limits of this comparison

- One Mac, one tree shape, a busy machine; memory figures are stable (three runs agree within
  0.05 MB), processor figures are indicative.
- The probe's handlers do nothing, so the product's own handling cost is not included.
- The footprint of a GPUI process that already loaded CoreFoundation is different from the probe's;
  that is why the deciding delta is watching against linked-only, not against the baseline.
- The real 100 MB gate was not run (the brief forbids it). One idle run in three already reads
  about 93.5 to 93.8 MB; 0.03 MB (native) or 0.55 MB (`notify`) is the watcher's share of that.
- Windows is not measured. Network shares are not tested.
