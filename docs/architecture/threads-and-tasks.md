# Threads and tasks

This page explains what runs where in gitMedussa 0.5.1, how results travel back to the interface,
how stale work is cancelled and dropped, where work is bounded, and what must never block. It is
for an engineer who wants to reason about concurrency in the code. The picture of the whole
process is on the [overview](overview.md#the-big-picture); the table of every thread is in the
[reference](reference.md#threads).

## The model in four sentences

1. One thread, GPUI's main thread, owns everything the window draws: the views, the commit store,
   the lane layout, the diff document and the blame model. Painting reads them with no lock.
2. Git work and heavy computation run on named worker threads or on GPUI's background executor
   (a pool of threads GPUI owns); they never touch a view.
3. Results come back as messages over channels. A foreground task (an `async` task GPUI runs on
   the main thread) drains each channel and applies what it holds.
4. Every piece of background work carries something that lets a newer request supersede it: a
   cancel handle, a page id, or a *generation*, a number bumped on every new request. A stale
   answer is either never sent or dropped on arrival.

## The threads, in brief

Most worker threads live in the library crate, `gitmedussa-core`. The application crate starts
the threads of the file history screen and its File view; they call the core for their Git work.

- **Per history load**: `gitmedussa-loader` and its scoped refs thread.
- **Per details worker**: `commit-details`, `file-content` and `file-diff-compute`, each started on
  first use. A tab has one details worker; an open file history screen has another for its Diff
  side.
- **Per ahead and behind count**: `gitmedussa-tracking` and up to four batch threads.
- **Per file history screen**: `file-history-log`, `file-history-later`, `file-history-sides`,
  the File view's `file-view-text` and `file-view-blame`, and a `file-log-reader` per file-log run.
- **Per Git run**: a `git-stderr` thread, and a `git-input` thread when the engine writes stdin;
  one `git-silence` watchdog for the whole process.
- **Per watched repository on Windows**: `gitmedussa-watch`. On macOS the watcher has no thread of
  its own; the system runs its callback on a dispatch queue.

GPUI's background executor takes short blocking jobs: the working-tree status, uncommitted diffs,
the refresh's reads, the settings write, large diff layouts and large frees. The list is in the
[reference](reference.md#jobs-on-gpuis-background-executor).

## How results come back to the main thread

Every core worker takes a **sink**, a closure it calls with each result. The application's sinks do
one thing: send the result on a `futures` channel and return whether the receiver is still there.
A foreground task, started with `cx.spawn`, drains the channel and applies each message to the view
through a weak handle. If the view is gone, the update fails and the task ends. If the receiver is
gone, the sink returns `false` and the worker stops.

For the history load, [`graph/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/session.rs)
passes this sink to `start_load`:

```rust
move |event| tx.unbounded_send(event).is_ok()
```

`GraphView::spawn_drain` ([`graph/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/view.rs))
polls the receiver with `std::future::poll_fn`, takes everything queued, applies it and notifies
once per drain, not once per batch.

The second pattern is for one-off blocking reads, used by the uncommitted panel, the refresh and
the settings write:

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
    tracking -- "Tracking: a batch of counts" --> drain
    watcher -- "WatchSignal tagged with its generation" --> drain
    silence -- "SilenceEvent, unbounded" --> drain
    drain --> views
```

## Cancellation and generations

A selection can change many times a second (a key held down), a refresh can start while a load
runs, and a tab can close at any moment. These mechanisms keep stale work from costing time or
showing wrong data.

| Work | How a newer request supersedes it | How a stale result is dropped |
|---|---|---|
| History load | The view replaces its whole `Session`. Dropping the old `LoadHandle` kills `git` and ends the thread; its receiver is dropped and its drain task cancelled in the same step | A dropped receiver makes the sink return `false`; a load that is stopped sends no final event |
| Commit details | Every `DetailsWorker::request` takes the next `Generation`. The inbox holds one request, the newest. The worker kills the running `diff-tree` pair through its `ChangesCancel`. It kills a commit read in flight, through its `ObjectCancel`, only if `cat-file` has been answering for more than 100 ms (`STALLED_READ_AFTER`): a healthy read takes about 0.1 ms and a kill costs a process start, so killing sooner would cost more than it saves | The worker checks the generation under the inbox lock before it sends; the panel compares generations and drops an older reply. `Error::Cancelled` is never delivered |
| File contents for a diff | A separate file generation, moved on by every new selection too. A large read or an MD5 stream is cancelled at once; any other read only if it is stalled, by the same 100 ms rule | As for details |
| Diff computation | Cannot be interrupted (the diff library has no hook). One compute runs and one waits; a newer request takes the waiting one's place, and a new selection discards it | A stale result is dropped and freed when it arrives |
| Watcher | Each started watcher is numbered; its signals carry the number | Signals of a replaced watcher are dropped |
| Status and refs reads | Each read takes a number when it starts | The view keeps a result only if no later read was kept already |
| File history, File view, blame | Starting a blame stops the one before; `Stop` kills the run's processes, even if it arrives before the thread has started `git` | Every message carries the number of its request or run |
| Anything of a tab | Each task and subscription of a page carries its `PageId` and looks the page up through the window | Work for a page that is gone finds nothing and stops |

### One commit selection, superseded

The sequence below follows the details worker when the user selects commit A and then, before its
changed files arrive, commit B.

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

The worker reads and sends the commit object before it starts the two `diff-tree` processes. So a
key held down through many commits starts runs only for the commit it rests on. The worker keeps
recent finished answers in a small cache, so stepping back and forth between recent commits needs
no `git`; its bounds are on the [Memory](memory.md#bounded-caches) page.

## Back-pressure: where work is bounded

Not every channel is bounded, and that is deliberate. Where a producer could outrun a consumer, the
bound sits somewhere else.

| Path | Bound |
|---|---|
| Loader to main thread | An unbounded channel. Everything it carries ends in the commit store anyway, batches are large (4,096 commits after the first 64), and the drain applies all that is queued in one go. The window does not pace the loader |
| A refresh's comparison load | Small batches, each dropped after it is compared, so the comparison holds no rows ([Loading the history](loading-history.md#reloading-and-comparing)) |
| Details requests | The inbox holds one request: the newest replaces any that has not started |
| Diff computations | One running, one waiting |
| File-log reader | A `sync_channel` of 4 blocks of 64 KiB: a slow consumer holds `git` back through the full pipe instead of filling memory |
| Watcher | No event queue at all: each path is sorted into a class and ORed into a bitset; one signal per burst |
| Refreshes | One at a time; signals during a refresh are merged into one more refresh |
| Commit search | A time slice per frame on the main thread (below) |
| Ahead and behind | At most 4 runs at once, inside a 3 s budget |
| Settings writes | One write for a burst of changes, at most one more after a write in flight |

## What runs on the main thread

Git never runs on the main thread, and no work there grows with the repository without a bound.
Some bounded work does run there. These are its costs, with their sources:

| Work | Bound | Cost, and its source |
|---|---|---|
| Laying out arriving rows | one push per row, never revisiting earlier rows | 48 ns a row in the layout's own benchmark (`tests/layout_bench.rs`, 2026-12-04), so about 0.2 ms for a batch of 4,096. A component figure, not part of the official benchmark |
| Commit search | one slice of about 500 µs a frame, at most 512 rows and about 32 KiB of text a step, only while the search is behind | 500 µs is a budget, not a measurement. In the 0.5.1 run, catching up with all 100,000 commits took 161.2 ms of wall time for a common word (18 slices) and 33.2 ms for a word that matches nothing (4 slices), paced by the frames |
| The finder's matching | the entries the window already holds: tabs, refs, the files the right panel lists | Not measured |
| Split and inline diff layouts | up to 40,000 lines and 2,000 hunks; larger ones are built on the background executor | About 2.4 ms per 20,000 lines, by a comment in the code (`diff/body.rs`), undated |
| Painting | the rows in view, from reusable buffers | Measured as frame times; see the [overview](overview.md#limits-and-open-questions) |
| The settings snapshot | one small text | Not measured |

## What must never block

- **The main thread never runs `git`, never waits for a worker and never joins a thread.** The
  loader's handle is dropped, not joined. Dropping a `DetailsWorker` only sets a flag, cancels and
  wakes the thread.
- **The main thread does no file reads or writes while the window runs**, with two exceptions, both the one small settings file. The program reads it once before GPUI
starts. It writes it synchronously at quit and at window close, so the last state reaches the disk. It also makes a few
  single-entry lookups: whether a repository folder still exists, and whether a folder has a
  `.git` entry when it is opened.
- **Painting does no work proportional to the history.** It fills a reusable `RowWindow` for the
  visible rows only and reads text from a cache of at most 512 rows.
- **A worker's sink must only hand the event on.** The worker waits for it.
- **The watcher callback does no I/O and no allocation per event**; it classifies the path and sets
  bits.
- **Large diff texts are freed off the main thread.** A diff text of 1 MiB or more is freed on the
  background executor.

## Limits and open questions

- **A stalled main thread.** The loader's channel is unbounded. If the main thread stopped draining
  it, the channel would grow to the whole history; at the measured 110 bytes a commit that is about
  11 MB for 100,000 commits. No test or measurement covers this case.
- **Panics.** The release build aborts on a panic, so a panic on any thread ends the process.
- **Races.** Which tests cover races between threads was not examined for this page.
- **Thread count.** The number of threads alive at idle has not been measured.
- **Windows.** See the [overview's limits](overview.md#limits-and-open-questions) for what has been tried on Windows. Specific here: the Windows watcher thread and the job objects.