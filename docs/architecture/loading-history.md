# Loading the history

This page follows a repository's history from the `git log` process to the rows on screen, for an
engineer who wants to change the loader or the commit store.

## The pipeline at a glance

The loader reads the history with **one streamed `git log` run per load**, on a thread of its own.
It parses the output into compact batches on that thread and sends them over a channel to the main
thread. The main thread appends each batch to the commit store and pushes its commits into the
lane layout one at a time. Nothing waits for the whole history: the first batch is small so the
first rows appear early, and the window draws whatever has arrived.

```mermaid
flowchart LR
    log["git log -z (streamed)"]
    parse["FieldReader and record parser (loader thread)"]
    batch["CommitBatch: flat arrays"]
    refs["for-each-ref (refs thread)"]
    chan["unbounded channel of LoadEvent"]
    drain["drain task (main thread)"]
    store["CommitTable"]
    layout["LaneLayout"]
    view["GraphView: visible rows only"]
    log --> parse --> batch --> chan
    refs -- "RefsKnown" --> chan
    chan --> drain
    drain -- "append" --> store
    drain -- "push_commit, one per row" --> layout
    store --> view
    layout --> view
```

The code is in [`crates/gitmedussa-core/src/load/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/load)
(the loader), [`store/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/store)
(the commit store) and, on the application side,
[`crates/gitmedussa/src/graph/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/session.rs)
(the `Session` that owns a load and its results).

<!-- decision: When the long-lived `git` process is built (Decided table) -->
Reading the history with one streamed run per load, and keeping long-lived processes for single objects only, is a recorded decision; see the [decision records](../decisions/index.md). [How Git is run](git-process.md#long-lived-and-one-shot-processes) explains the difference from the records' wording.

## Starting a load before the window exists

The loader needs no window and no GPUI. `launch` in
[`crates/gitmedussa/src/lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs)
uses that to overlap the two slowest parts of a start:

1. It reads the settings file (one small file) to learn which tab was active when gitMedussa last
   closed.
2. If there is such a tab, or a folder on the command line, it calls
   `Session::start(path, LoadOptions::default())` and attaches the watcher hook, **before**
   `gpui_platform::application()` runs.
3. Only then does GPUI start, bind the keys, build the menus and open the window. By the time the
   window's first frames are planned, `git log` has usually produced the first batch. The rows wait
   for the window rather than the other way round. (`GraphView::start` drains whatever has already
   arrived before the view's first draw.)

Only the active tab loads at start. Other restored tabs are created but not started; each loads the
first time it is shown. A tab opened later with the folder picker starts its load at once, with its
view already in place.

## What the loader thread does

`start_load(folder, options, sink)` returns a `LoadHandle` at once and starts the thread
`gitmedussa-loader`. In order, except where noted:

1. **Check Git and open the repository.** `git --version` and the `rev-parse` open run (see
   [How Git is run](git-process.md)). Nothing else runs in the folder before both pass, so an
   unchecked `git` never runs there and a folder Git refuses is never read. Then `Opened` is sent.
   The application's sink runs its `OpenedHook` here, still on the loader thread. That is how the
   watcher starts for this repository before the history arrives.
2. **Find the stashes.** In a repository using the files ref format, the loader reads the *reflog*
   of `refs/stash` (the file in which Git records each value a ref has had) directly: a few
   `stat`s and one read, no `git` run. Only in a *reftable* repository (Git's newer ref storage,
   which has no reflog file to read) does it ask Git, after `git log` has started and while the log
   waits for the answer: `rev-parse --show-ref-format`, then `log -g refs/stash`.
3. **Start `git log`.** The command, after the global options of every run, is:

    ```text
    git log --no-ext-diff --no-textconv --submodule=short --date-order --date=raw -z
            --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s --branches --remotes --tags HEAD --
    ```

    with `GIT_FLUSH=0`, so Git writes in large blocks instead of flushing after each commit.
    `--date-order` puts parents below their children, which the lane layout relies on. `--all` is
    not used, since it would add `refs/stash` and `refs/notes`. `HEAD` is listed so a detached head
    shows. An unborn `HEAD` (an empty repository) makes Git refuse it, and the loader repeats the
    run once without it. Stash commits are extra starting points written to stdin
    (`--ignore-missing --stdin`), never on the command line, so any number of stashes works.
4. **List the refs in parallel.** A scoped thread, `gitmedussa-refs`, runs `for-each-ref` (and
   `rev-parse --verify --quiet HEAD^{commit}` only for a detached head) while the log streams. It
   sends the result as `RefsKnown`, whenever it is ready. The crate guide measured this parallel run
   as costing nothing measurable against running without refs.
5. **Parse and send batches.** Described below.
6. **Finish.** `Finished { total, stashes_unresolved }` goes out after every batch and after the
   refs. A failure sends `Failed(error)`; the rows already sent stay valid. A load that is stopped
   sends nothing more.

### The events

`LoadEvent` ([`event.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/event.rs))
is the whole protocol between the loader and its owner:

| Event | When | Guarantee |
|---|---|---|
| `Opened(RepositoryInfo)` | once, first | before any batch and before `RefsKnown` |
| `Commits(CommitBatch)` | as the log is parsed | rows follow the rows of earlier batches |
| `RefsKnown(Vec<GitRef>)` | when `for-each-ref` ends | before, between or after batches; never after `Finished` |
| `StashesKnown(Vec<Stash>)` | only when stashes exist, after the batch holding their rows | a later one replaces an earlier one |
| `Finished { total, stashes_unresolved }` | once, last | `total` equals the rows of all batches |
| `Failed(Error)` | instead of `Finished` | rows already sent stay valid |

## Parsing the stream

The loader reads the output in blocks of 256 KiB. Each commit is six NUL-terminated fields: id,
parent ids, author date (seconds and offset), author name, author email, subject. A NUL cannot
occur inside a field, so record boundaries are certain whatever bytes a commit message holds. A
`FieldReader` splits fields without copying them. The record parser
([`load/record.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/record.rs))
caps a name or an email at 1,024 bytes and a subject at 2,048 bytes, so a hostile repository cannot
make one row huge.

`LoadOptions` sets the batching: a first batch of 64 rows, sent as soon as it is parsed, then
batches of 4,096. A later batch that is not full goes out anyway after 30 ms, so a slow Git still
shows progress. The constants are in the [reference](reference.md#loading-the-history).

## The commit store

A `CommitBatch` ([`store/batch.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/batch.rs))
holds one chunk of history in flat arrays, with nothing allocated per commit. It holds the 20-byte ids, one
24-byte record per commit, all parent ids in one shared array, all subjects in one text buffer,
and the authors new since the batch before, numbered once per load. The field list is in the
[reference](reference.md#loading-the-history).

The loader trims the vectors to size before it sends a batch. Appending a batch to the `CommitTable`
([`store/table.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/table.rs))
moves it in without copying or parsing it again. A row (a `RowIndex`, a `u32`) is found by binary
search over the batches, and reading it (`CommitView`) allocates nothing. There is no map from every
commit id to its row.

**Labels** (the branch, tag and stash badges of a row) are kept apart in
[`store/labels.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/labels.rs).
The refs are sorted by target commit, and only the ref targets (hundreds, not 100,000) are hashed.
Each arriving row is looked up once, and a row's labels are one slice. A ref whose commit has not
arrived yet simply waits in the table. That is why `RefsKnown` can arrive before, between or after
the batches.

**Memory.** The crate guide measured 10.99 MB for 100,000 commits on the benchmark data, 110 bytes
a commit in 26 batches: subjects 4.2 MB, ids 2.0 MB, the records 2.4 MB, parent ids 2.3 MB. It gives
no date; the machine was an M1 Pro running other builds. This is a component measurement, not part
of the official benchmark. (The module documentation's own estimate is about 100 bytes a commit: 20
for the id, 24 for the record, 20 to 24 for the parents, plus the subject.) The lane layout adds a
few bytes a row (see [Graph layout](graph-layout.md)).

## On the main thread

`Session` owns the `LoadHandle`, the receiver, the `CommitTable`, the `LaneLayout` and a
`LoadStatus` (`Loading`, `Finished`, `Failed` or `Stopped`). The loader's sink is one line,
`tx.unbounded_send(event).is_ok()`, so the loader never waits for the window.

`GraphView::start` first calls `drain_now`, so rows that arrived before the window existed are in
its first frame. Then it starts a foreground drain task that polls the channel. Each wake-up applies
**every** queued event and notifies the view **once**:

- `Commits(batch)`: `store.append(batch)`, then `layout.push_commit(id, parents)` for each new row,
  in order. The layout is incremental, so each push is a few tens of nanoseconds and never revisits
  earlier rows.
- `RefsKnown`: the refs (plus a ref for each known stash) go to `store.set_refs`, and the head text
  is taken from them.
- `StashesKnown`: the stash list replaces the previous one and the stash labels are rebuilt.
- `Finished` or `Failed`: the status changes and the task stops polling.

Painting then asks the layout for the visible rows only (see [Graph layout](graph-layout.md) and
[Interface layer](ui-gpui.md)).

## The first quarter second

![Timeline from launch to the first rows on the 100,000-commit benchmark repository](../assets/diagrams/open-repository-light.svg#only-light)
![Timeline from launch to the first rows on the 100,000-commit benchmark repository](../assets/diagrams/open-repository-dark.svg#only-dark)

The timeline shows the official 0.5.1 benchmark on the reference machine: the 100,000-commit
synthetic repository, warm start, medians of 10 launches. The process reaches `main` at 6.6 ms,
presents its first frame at 216.9 ms (210.3 ms after `main`), and presents its first frame with
commit rows at 217.5 ms (worst launch 242 ms). The loader timings drawn under the axis come from an older measurement in the crate guide, on a
machine under some load. They are for orientation only. With a *commit-graph file* (an index Git can write that lists every commit with its parents and
date, so the history need not be walked first), `Opened` came at about 20 ms, `RefsKnown` at 37 to 40 ms, and the first batch of 64 rows at 68 to 72 ms after `start_load`. They are drawn from `main`.

In the measurements there are, **the window, not Git, is the long pole**. The first batch is parsed
well before GPUI has opened the window and presented its first frame, so it waits in the channel
and is drained into the first frames. That conclusion mixes the official run with the older loader
measurement, so it holds only as far as the two agree.

```mermaid
sequenceDiagram
    participant M as Main thread
    participant L as gitmedussa-loader
    participant R as gitmedussa-refs
    participant G as git
    M->>M: read settings.txt
    M->>L: Session::start (start_load)
    L->>G: git --version, then rev-parse (open)
    L-->>M: Opened (queued)
    M->>M: GPUI starts, window opens
        L->>G: git log -z (streamed)
    L->>R: start the refs thread
    R->>G: for-each-ref
    G-->>L: first records
    L-->>M: Commits, first 64 rows (queued)
    R-->>M: RefsKnown (queued)
    M->>M: drain_now, append and push_commit
    M->>M: first frame with rows
    G-->>L: rest of the history
    L-->>M: Commits, 4,096 rows each
    L-->>M: Finished
```

The exact interleaving of the queued events with the window's start varies from run to run. The
diagram shows the order on the loader's side, which is fixed, and the usual case on the window's
side. The crate guide's rerun gives `Finished` at 597 to 601 ms after `start_load` for the whole
100,000-commit history; the official benchmark does not time the whole load.

<!-- decision: Milestone 1 never writes into a repository (Decided table) -->
Without a commit-graph file, Git must walk the history before it can print in date order, so the first batch takes about eight times longer. The crate guide measured 529 to 531 ms for the first 64 rows without the file, against 62 to 67 ms with it, on an M1 Pro under heavy load and with an earlier order of runs. gitMedussa never writes the file itself. For a repository of 10,000 commits or more without one, it shows a hint with the command `git commit-graph write --reachable`. See the [decision records](../decisions/index.md).

## Stashes in the history

A stash is a commit with two or three parents: the commit it was made on, a helper commit for the
index, and possibly a helper for untracked files. Shown as Git stores it, a stash would draw two
extra lanes for helpers nobody asked to see. The loader turns each stash into **one row with one
parent**, the commit it was made on, and hides its helpers.

```mermaid
flowchart TB
    subgraph stored["As Git stores it"]
        s1["stash commit"]
        b1["base: the commit it was made on"]
        i1["index helper"]
        u1["untracked helper (optional)"]
        s1 -- "parent 1" --> b1
        s1 -- "parent 2" --> i1
        s1 -- "parent 3" --> u1
        i1 -- "only parent" --> b1
    end
    subgraph shown["As gitMedussa shows it"]
        s2["stash row"]
        b2["base"]
        s2 -- "one parent" --> b2
    end
    stored --> shown
```

One rule governs this ([`load/stashes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/stashes.rs)):
everything a load without stashes would show is shown by the load with them, as the same rows in the
same order with the same parents. In detail:

- A start commit that a ref, `HEAD` or another row names is an ordinary row with all its parents.
- A start commit with two or three parents counts as a stash if its second parent has exactly one
  parent, the stash's first parent, and its third parent, if present, has none. The loader decides
  this once the refs are known. Rows after a stash wait for them at most `stash_wait` (250 ms) in
  all.
- If the refs come too late, fail, or hold an entry that is not a commit, nothing is hidden in this
  load, and `Finished` carries `stashes_unresolved: true`. The rows are then the plain history,
  helpers included.
- From a stash on, the loader holds records back until its helpers' records have arrived, at most
  1,024 of them. A stash whose helpers are not there by then is not a stash.

While `stashes_unresolved` is false, the code's documentation states that the rows and the stash
list depend on the repository alone: no decision depends on thread timing, batch size, or which of
the refs and the log finish first.

## Reloading and comparing

When the watcher reports a change, the refresh planner
([`refresh/plan.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/refresh/plan.rs))
decides what the history needs, in one of three modes:

| Mode | Used when | What happens |
|---|---|---|
| `Skip` | only working files, the index or an in-progress operation changed | the history is not read |
| `IfRefsDiffer` | the window's catch-up (the window came back after the watcher may have missed changes) with nothing else heard | the refs are read alone; the history is loaded only if they differ from the refs the graph was built with |
| `Compare` | refs or the stash changed, a rescan, no working watcher, or an earlier comparison owed | a second, comparison load streams the whole `git log` again in batches of 512 rows and compares each with the rows shown, keeping none of it |

The comparison ends in one of five results, a `Checked` value
([`graph/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/session.rs)):

| Result | Meaning | What the view does |
|---|---|---|
| `Labels` | the history is the same, row for row | replaces only the labels and the stash list |
| `Rebuild` | the first batch differs | the comparison load becomes the new ordinary load |
| `Restart` | it differs after rows were dropped | starts a new load |
| `Retry` | the load says nothing may be built from it, as when its stashes were left unresolved | keeps the view; the next refresh compares again |
| `Failed` | the comparison failed | keeps the view |

The graph is rebuilt only when something differs. How changes are detected and scheduled is on the
[Watcher](watcher.md) page.

## Search over the loaded history

Commit search ([`store/search.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/search.rs),
driven by [`graph/search.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/search.rs))
runs over the `CommitTable` on the main thread, without Git. The query is case-folded once. The
view then spends one short time slice per frame on it, only while the search is behind, so a search
never blocks a frame. It follows a load that is still streaming: rows that arrive later are searched
as they come. Its budget and measured times are on
[Threads and tasks](threads-and-tasks.md#what-runs-on-the-main-thread).

## Stopping

`LoadHandle::cancel`, dropping the handle, or a sink returning `false` stops a load: every `git` run
of the load is killed, the thread ends, and no further event is sent. Closing a tab, opening another
folder in it, or a refresh that replaces the session all go through this. Each tab has its own load
and session; loads of different tabs share nothing.

## Limits and open questions

- **Scale.** Loads are measured at 100,000 commits. Larger histories have not been measured.
- **The whole load** is timed only by the crate guide's rough measurement, not by the official
  benchmark.
- **One machine, synthetic data.** The official figures come from the reference machine and the
  synthetic repository. The commit-graph comparison and the loader timings come from the crate
  guide, on a loaded machine, undated.
- **The stash rule's independence from timing** is stated in the code's documentation; this page
  did not check which test pins it.
- **Windows.** See the [overview's limits](overview.md#limits-and-open-questions) for what has been tried on Windows. There are no Windows load figures.