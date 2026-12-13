# Threads and tasks

This page lists every thread and task gitMedussa 0.5.1 runs, what runs where, how results travel back to the interface, how stale work is cancelled and dropped, where work is bounded, and what must never block. It is for an engineer who wants to reason about concurrency in the code.

## The model in four sentences

1. One thread, GPUI's main thread, owns everything the window draws: the views, the commit store, the lane layout, the diff document and the blame model. Painting reads them with no lock.
2. All Git work and all heavy computation run on named threads of `gitmedussa-core` or on GPUI's background executor; they never touch a view.
3. Results come back as messages over channels, which a foreground task (an `async` task GPUI runs on the main thread) drains and applies.
4. Every piece of background work carries something that lets a newer request supersede it (a cancel handle, a generation number, or a page id), so a stale answer is either never sent or dropped on arrival.

![Threads, crates and Git child processes of gitMedussa](../assets/diagrams/architecture-light.svg#only-light)
![Threads, crates and Git child processes of gitMedussa](../assets/diagrams/architecture-dark.svg#only-dark)

The picture shows the one gitMedussa process: the main thread with the views on the left, the core's worker threads in the middle with GPUI's background executor and the watcher below them, the `git` child processes on the right, and the disk at the bottom. The tables below say the same in detail.

## Every thread

Thread names are the ones passed to `std::thread::Builder::name` in the product code. Threads started only by tests are left out.

| Thread | How many, how long | What it does | Source |
|---|---|---|---|
| main (GPUI) | one, the whole run | Views, layout and painting; draining channels; commit search in 500 µs slices; the finder's matching; the settings snapshot | [`crates/gitmedussa/src/lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs) |
| `gitmedussa-loader` | one per history load | Checks Git, opens the repository, reads the stashes, streams and parses `git log`, sends batches | [`load/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/mod.rs) |
| `gitmedussa-refs` | one per load, a scoped thread of the loader | `for-each-ref` (and `rev-parse HEAD` for a detached head) in parallel with the log | `load/mod.rs` |
| `commit-details` | one per repository, started by the first selection | Commit object, changed files, line counts, the answer cache; owns the first object reader | [`details/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/mod.rs) |
| `file-content` | one per repository, started by the first diff | File contents for diffs and MD5 streams; owns the second object reader | [`details/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/file.rs) |
| `file-diff-compute` | one per repository, started by the first diff to compute | Runs the line diff; one compute at a time | `details/file.rs` |
| `gitmedussa-tracking` | one per ahead and behind step | Lists upstreams and counts ahead and behind | [`panel/tracking.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/tracking.rs) |
| `gitmedussa-tracking-batch` | up to `BATCH_PROCESSES` (4) scoped threads | One counting run each, `BATCH_BRANCHES` (25) branches a batch, inside a 3 s budget | [`panel/tracking/batch.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/tracking/batch.rs) |
| (unnamed) | one scoped thread per batched count | The 3 s budget timer: halts the batch threads when it runs out | `panel/tracking/batch.rs` |
| `file-history-log` | one per open file history screen | The earlier history of the file | [`history/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/source.rs) |
| `file-history-later` | one per screen | The ancestor check and the later commits | `history/source.rs` |
| `file-history-sides` | one per screen | The trees and blobs of the selected row, through its own object reader | `history/source.rs` |
| `file-log-reader` | one per file-log run, 64 KiB stack | Reads `git log` output into a bounded channel so the parser can wait with a time limit | [`file_log/pump.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/file_log/pump.rs) |
| `file-view-text` | one per File view | The text of the file at a commit, through its own object reader; only the newest request is answered | [`history/file_view/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/file_view/source.rs) |
| `file-view-blame` | one per blame run, at most one at a time | Reads `git blame --incremental` and sends batches | `history/file_view/source.rs` |
| `history-uncommitted-diff` | one per request | The diff of the file history's "Uncommitted changes" row | [`main_window/history_uncommitted.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/history_uncommitted.rs) |
| `git-stderr` | one per streamed run, 64 KiB stack | Drains stderr and keeps 16 KiB for the error message | [`git/stream.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/stream.rs) |
| `git-input` | one per run whose stdin the engine writes | Writes the input, so a full output pipe never stalls the writer | [`git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs) |
| `git-silence` | one for the whole process, 64 KiB stack, started by the first watched run | The silence watchdog; sleeps without a timeout when no read is blocked | [`git/silence.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs) |
| `gitmedussa-watch` | Windows only: one per watched repository, 256 KiB stack | `ReadDirectoryChangesW` and the coalescing timer | [`watch/windows.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/windows.rs) |
| FSEvents queue | macOS only: no thread of gitMedussa's own | libdispatch runs the FSEvents callback and the timer on a serial queue it owns | [`watch/macos.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/macos.rs) |

**GPUI's background executor** is a pool of threads GPUI owns. The product gives it short, blocking jobs through `cx.background_spawn` or `cx.background_executor().spawn`: the working-tree status read, the diff of an uncommitted file and the files of a stash (all through a repository's `WorkTreePort`), the refresh's refs, stash and ignored-folder reads, the left panel's remotes and open reads, the settings write, building the split and inline layouts of a large diff, and freeing a large diff text off the main thread. Its timers (`background_executor().timer`) pace the settings pause, the blame settle delay, the "Copied" feedback and the refresh retry.


## How results come back to the main thread

Every core worker takes a **sink**, a closure it calls with each result. The application's sinks do one thing: send the result on a `futures` channel and return whether the receiver is still there. A foreground task, started with `cx.spawn`, drains the channel and applies each message to the view through a weak handle. If the view is gone, the update fails and the task ends; if the receiver is gone, the sink returns `false` and the worker stops.

For the history load, [`graph/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/session.rs) passes this sink to `start_load`:

```rust
move |event| tx.unbounded_send(event).is_ok()
```

and `GraphView::spawn_drain` ([`graph/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/view.rs)) polls the receiver with `poll_fn`, takes everything queued, applies it and notifies once per drain, not once per batch.

The second pattern is for one-off blocking reads, used by the uncommitted panel, the refresh and the settings write:

```rust
cx.spawn(async move |this, cx| {
    let read = cx.background_executor().spawn(async move { port.read_status(origin) }).await;
    this.update(cx, |this, cx| { /* apply, if still current */ })
})
```

```mermaid
flowchart LR
    subgraph core["gitmedussa-core threads"]
        loader["gitmedussa-loader"]
        details["commit-details and file-content"]
        tracking["gitmedussa-tracking"]
        watcher["watcher callback"]
        silence["git-silence"]
    end
    subgraph main["main thread"]
        drain["foreground drain tasks"]
        views["views and models"]
    end
    loader -- "LoadEvent, unbounded" --> drain
    details -- "DetailsEvent and FileEvent, unbounded" --> drain
    tracking -- "counts per batch" --> drain
    watcher -- "WatchSignal tagged with its generation" --> drain
    silence -- "SilenceEvent, unbounded" --> drain
    drain --> views
```

## Cancellation and generations

A selection can change many times a second (a key held down), a refresh can start while a load runs, a tab can close at any moment. These are the mechanisms that keep stale work from costing time or showing wrong data.

| Work | How a newer request supersedes it | How a stale result is dropped |
|---|---|---|
| History load | The view replaces its whole `Session`: the old `LoadHandle` is dropped (which kills `git` and ends the thread), its receiver is dropped and its drain task is cancelled in the same step | A dropped receiver makes the sink return `false`; a load that is stopped sends no final event |
| Commit details | Every `DetailsWorker::request` takes the next `Generation`. The inbox holds one request, the newest; the running `diff-tree` pair is killed through its `ChangesCancel`; a commit read in flight is killed through its `ObjectCancel` only if `cat-file` has been answering it for more than `STALLED_READ_AFTER` (100 ms), since a healthy read takes about 0.1 ms and a kill costs a process start | The worker checks the generation under the inbox lock before it sends; the panel compares generations and drops an older reply. `Error::Cancelled` is never delivered |
| File contents for a diff | A separate file generation, moved on by every new selection too. A large read or an MD5 stream is cancelled at once; any other read only if it is stalled, by the same 100 ms rule | As for details |
| Diff computation | Cannot be interrupted (the diff library has no hook). One compute runs and one waits; a newer request takes the waiting one's place, and a new selection discards it | A stale result is dropped and freed when it arrives |
| Watcher | Each started watcher is numbered; its signals carry the number | Signals of a replaced watcher are dropped |
| Status and refs reads | Each read takes a number when it starts | The view keeps a result only if no later read was kept already |
| File history, File view, blame | Starting a blame stops the one before; `Stop` kills the run's processes, even if it arrives before the thread has started `git` | Every message carries the number of its request or run |
| Anything of a tab | Each task and subscription of a page carries its `PageId` and looks the page up through the window | Work for a page that is gone finds nothing and stops |

### One commit selection, superseded

The sequence below follows the details worker when the user selects commit A and then, before its changed files arrive, commit B.

```mermaid
sequenceDiagram
    participant UI as Main thread (panel)
    participant W as commit-details thread
    participant G as git child processes
    UI->>W: request(A), generation 7
    W->>G: cat-file --batch: commit A
    G-->>W: commit object
    W-->>UI: Commit(A), generation 7
    W->>G: diff-tree --raw and diff-tree --numstat (A)
    UI->>W: request(B), generation 8
    Note over W: supersede: kill the diff-tree pair of A
    G-->>W: end of output (killed)
    Note over W: Cancelled is swallowed, nothing sent for A
    W->>G: cat-file --batch: commit B
    W-->>UI: Commit(B), generation 8
    W->>G: diff-tree pair (B)
    G-->>W: file list
    W-->>UI: Files(B), generation 8
    G-->>W: line counts
    W-->>UI: FilesFinal(B), generation 8
    Note over UI: any reply older than 8 still queued is dropped
```

The commit object is read and sent before the two `diff-tree` processes start, so a key held down through many commits starts runs only for the commit it rests on. A finished answer (the commit object and its changed-file list) is kept in the worker's cache, up to `CACHE_MAX_ENTRIES` (8) answers and `CACHE_MAX_BYTES` (2 MiB) together; an answer larger than half of that is not kept. Stepping back and forth between recent commits is answered without `git`. File contents and diffs are not in this cache.

## Back-pressure: where work is bounded

Not every channel is bounded, and that is deliberate. Where a producer could outrun a consumer, the bound sits somewhere else.

| Path | Bound |
|---|---|
| Loader to main thread | An unbounded channel. Everything it carries ends in the commit store anyway, batches are large (4,096 commits after the first 64), and the drain applies all that is queued in one go. The loader is not paced by the window |
| A refresh's comparison load | Batches cut to `COMPARE_BATCH` (512 commits), each dropped after it is compared, so the comparison holds no rows |
| Details requests | The inbox holds one request: the newest replaces any that has not started |
| Diff computations | One running, one waiting |
| File-log reader | A `sync_channel` of `IN_FLIGHT` (4) blocks of 64 KiB: a slow consumer holds `git` back through the full pipe instead of filling memory |
| Watcher | No event queue at all: each path is sorted into a class and ORed into a bitset; one signal per burst |
| Refreshes | One at a time; signals during a refresh are merged into one more refresh |
| Commit search | Runs on the main thread in slices of 500 µs a frame, at most 512 rows and about 32 KB of text a step |
| Ahead and behind | At most 4 runs at once, inside a 3 s budget |
| Settings writes | One write for a burst of changes, at most one more after a write in flight |

## What must never block

- **The main thread never runs `git`, never waits for a worker and never joins a thread.** The loader's handle is dropped, not joined; dropping a `DetailsWorker` only sets a flag, cancels and wakes the thread.
- **The main thread does no file reads or writes while the window runs**, with two exceptions that are one small file each: the settings file is read once before GPUI starts, and written synchronously at quit and at window close so the last state reaches the disk. It also makes a few single-entry lookups: whether a repository folder still exists, and whether a folder has a `.git` entry when it is opened.
- **Painting does no work proportional to the history.** It fills a reusable `RowWindow` for the visible rows only and reads text from a cache of at most 512 rows.
- **A worker's sink must only hand the event on.** The worker waits for it.
- **The watcher callback does no I/O and no allocation per event**; it classifies the path and sets bits.

Large diffs are the one place where the main thread might otherwise do heavy work: the split and inline layouts are built on the main thread only up to `FOREGROUND_BUILD_LINES` (40,000 lines) and `FOREGROUND_BUILD_HUNKS` (2,000 hunks); above that the build runs on the background executor and the previous layout stays on screen until it arrives. A diff text of 1 MiB or more (`DROP_OFF_THREAD_BYTES`) is freed on the background executor.
