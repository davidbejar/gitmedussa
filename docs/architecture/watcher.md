# Watcher and automatic refresh

This page explains how gitMedussa notices that a repository changed on disk (a commit made in a
terminal, a file saved in an editor, a branch switched) and refreshes what it shows without a
reload. The idea: the watcher only says which kinds of things changed; the refresh decides what to
read again, and when. It is for an engineer working on the watcher or the refresh, or wondering why
a change took a moment to appear.

## Overview

```mermaid
flowchart LR
    os["System: FSEvents or ReadDirectoryChangesW"]
    classify["Classifier: path to a class"]
    hub["Hub: pending classes, one timer"]
    signal["WatchSignal::Changed(classes)"]
    handoff["WatchHandoff: tagged channel"]
    schedule["RefreshSchedule"]
    plan["plan: reads and history mode"]
    reads["typed Git reads"]
    view["views updated"]
    os --> classify --> hub
    hub -- "after 200 ms quiet, or 5 s" --> signal --> handoff --> schedule
    schedule -- "window allows, none running" --> plan --> reads --> view
```

The watcher ([`crates/gitmedussa-core/src/watch/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/watch))
sorts each change into a class. The refresh
([`crates/gitmedussa-core/src/refresh/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/refresh))
is a set of pure functions with no thread and no Git run;
[`crates/gitmedussa/src/graph/refreshing.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/refreshing.rs)
wires it into the window.

<!-- decision: File watcher (Decided table) -->
The watcher uses the systems' own calls rather than the `notify` crate. The measurements behind that choice are in the [watcher comparison](watcher-comparison.md), and the decision in the [decision records](../decisions/index.md).

## What is watched

`Watcher::start` watches three folders of one repository: the working files, the git dir and the
common dir. A linked worktree or a submodule keeps its git dir outside its working files, so all
three are given; a folder that lies inside another is not watched twice. The watcher starts on the
loader thread as soon as the history load has opened the repository (`OpenedHook`, see
[Loading the history](loading-history.md)), before the first read, so no change can fall between
the read and the watch.

| System | Mechanism | Threads | Notes |
|---|---|---|---|
| macOS | One FSEvents stream for all the folders, with file-level events (`kFSEventStreamCreateFlagFileEvents`), a latency of `FSEVENTS_LATENCY` (50 ms) | none of gitMedussa's own: the callback and the timer run on a serial dispatch queue | No `WatchRoot` flag (it would hold a file descriptor for every ancestor folder) and no `NoDefer`. At most 256 streams per process (`STREAM_BUDGET`, half the measured limit of 512); a start beyond it fails clearly with `TooManyWatches`. A folder on a network volume is refused (`NotLocal`) |
| Windows | `ReadDirectoryChangesW` with overlapped I/O, one directory handle per watched folder (one for an ordinary repository), a 64 KiB buffer each (`BUFFER_BYTES`), at most `MAX_DIRS` (3) | one thread, `gitmedussa-watch`, 256 KiB stack | A buffer overflow becomes a rescan. A UNC path or a mapped network drive is refused (`NotLocal`). Folders are read in turn (`turns.rs`), because `WaitForMultipleObjects` reports only the lowest signalled handle and a busy folder would starve the others |
| Other systems | none | | `CannotWatch::Unsupported` |

## Sorting events into classes

The system's callback does one thing per path: it sorts the path into a class and ORs that class
into a pending set ([`watch/classify.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/classify.rs)).
There is **no queue of events**, so memory stays bounded however many events arrive, and the
callback does no I/O and no allocation per event.

| Class (`Changes`) | Raised by |
|---|---|
| `REFS` | `HEAD`, anything under `refs/`, `packed-refs`, `reftable/`, `shallow` |
| `INDEX` | the index |
| `OPERATION` | the markers of a merge, rebase, cherry-pick or revert in progress |
| `STASH` | `refs/stash` or its reflog |
| `WORK_FILES` | the working files, and what decides which of them are untracked (`.gitignore` files, `info/exclude`, `info/sparse-checkout`, `info/attributes`) |
| `IGNORE_RULES` | an ignore-rule file, or a creation or rename at a folder Git ignores as a whole; always comes with `WORK_FILES` |
| `RESCAN` | events dropped or overflowed, the watched folder itself changed, the configuration changed, or a path in the git dir was not recognised. It stands for every other class |

Git's own noise is dropped: lock files, `objects/`, reflogs other than the stash's, `ORIG_HEAD`,
`FETCH_HEAD` and similar files that never change what the views show. Working files are never
dropped by name, since a repository may track `target/` or a file ending in `~`. They are dropped
only below the folders Git ignores as a whole, which the refresh reads with an `IgnoredFolders`
status run and hands to `Watcher::set_ignored_dirs`. An unknown path inside the git dir becomes
`RESCAN`: an extra refresh is better than a missed one.

## Merging a burst into one signal

The *hub* ([`watch/hub.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/hub.rs))
is the state one watcher shares between the system's callback, its timer and the main thread: the
pending classes, and **at most one timer armed** at a time. With nothing pending no timer is armed,
so an idle watcher never wakes up. The sink gets one `WatchSignal::Changed(classes)`:

- once nothing has changed for `QUIET`, **200 ms** (four times the FSEvents latency, so a burst
  still running is never taken for a quiet moment), or
- `MAX_WAIT`, **5 s**, after the first change of a burst that never pauses (a long build or
  checkout), so the view is never stale for long.

An example, with made-up times, of both rules:

```mermaid
sequenceDiagram
    participant S as System callback
    participant H as Hub
    participant M as Main thread
    S->>H: change at 0 ms (index)
    Note over H: arm the timer for 200 ms
    S->>H: change at 60 ms (a working file)
    Note over H: move the timer to 260 ms
    S->>H: change at 130 ms (a working file)
    Note over H: move the timer to 330 ms
    Note over H: 330 ms: quiet for 200 ms
    H->>M: Changed(INDEX and WORK_FILES)
    S->>H: a build writes without a pause, from 1 s
    Note over H: the quiet time never comes
    H->>M: Changed at 6 s, 5 s after the burst began
```

A watcher that dies (its folder deleted on Windows, for example) sends `WatchSignal::Lost`.
`Watcher::pause` is strict (no signal after it returns), and `resume` returns everything that
changed meanwhile; the application uses the pair only in `WatchPort::take_pending`, to collect what
is pending at a given moment.

The signal crosses to the main thread through a `WatchHandoff`: an unbounded channel whose messages
carry the number of the watcher that sent them, so a replaced watcher's late signals are dropped.

## Deciding when to refresh

`RefreshSchedule` ([`refresh/schedule.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/refresh/schedule.rs))
is a pure state machine that owns no timer and no thread:

- **One refresh at a time.** Signals that arrive during a refresh are merged (the union of their
  classes), and one more refresh runs after it. There is never a queue of refreshes.
- **Not during the first load.** A signal that arrives while the repository's first load runs waits
  for it.
- **Held while the window does not allow a refresh**, then one catch-up refresh when it comes back.
  On macOS a refresh runs while any part of the window is visible. On Windows it runs only while
  gitMedussa is the active window, because Windows reports minimised and hidden windows, not covered
  ones. The rule ([`refresh/window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/refresh/window.rs))
  is the maintainer's decision of 2026-12-06.
- **Held while the tab is in the background.** Its watcher goes on; its signals wait until the tab
  is shown, which starts a refresh only if something was held.
- **Each window activation refreshes once**, watched or not (except during the launch's first
  load). This is the safety net for what a watch cannot hear, such as a repository folder renamed
  on macOS.
- **After Git was stopped for silence**, nothing starts by itself until the next change on disk or a
  manual refresh. The window asks for one retry after 180 s (see
  [How Git is run](git-process.md#when-git-does-not-answer)).

## Deciding what to read

`plan` ([`refresh/plan.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/refresh/plan.rs))
turns the classes into reads, so a refresh stays as small as the change:

| Heard | Reads | History |
|---|---|---|
| `WORK_FILES`, `INDEX` or `OPERATION` only | the working-tree status | not read (`Skip`) |
| `REFS` | status and remotes | compared (`Compare`) |
| `STASH` | the stash list | compared |
| `RESCAN`, or no working watcher | everything | compared |
| a window catch-up with nothing heard | the refs and the status | loaded only if the refs differ (`IfRefsDiffer`) |

The ignored folders are re-read after a change to the index or to an ignore-rule file, after a
rescan or catch-up, and after a manual refresh. "Compared" means a second load streams the whole
history again and compares it with the rows shown; the graph is rebuilt only when something
differs. [Loading the history](loading-history.md#reloading-and-comparing) describes that
comparison.

## Measured

From the official 0.5.1 benchmark on the reference machine, with the 100,000-commit synthetic
repository open and the watcher on (recorded, not gated):

| Figure | Median |
|---|---|
| A new file made on disk to the view showing it | 316.0 ms (5 runs) |
| Processor use over about 30 s of idle | 0.00 % of one core |

Every change waits at least the watcher's 200 ms quiet window before the refresh starts; the rest
of the 316 ms was not broken down.

## Limits and open questions

- After the repository folder is renamed, or a folder above it moves, the watch is not reliable. On
  macOS it hears nothing more. On Windows, deleting the folder ends the watch with `Lost`, and
  renaming it is not reported. The activation catch-up checks `Watcher::still_valid` and starts a
  new watcher when it fails.
- A minimised window never refreshes by itself; a manual refresh still runs.
- A repository on a network volume is not watched, on either system; the activation catch-up and
  the manual refresh still work there.
- **Not measured**: the cost of watching a very large work tree, a large checkout or rebase,
  folders kept in sync by cloud storage, and case-insensitive file systems.
- **Windows.** The Windows watcher is read from the code and runs in CI. It has not been tried by
  hand for 0.5.0 or 0.5.1, and there are no Windows figures.
