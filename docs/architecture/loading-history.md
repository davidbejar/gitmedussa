# Loading the history

This page follows a repository's history from the `git log` process to the rows on screen: who starts the load, how the output is parsed and packed, how the batches reach the window, how stashes and refs join in, where the time goes in the first quarter second, and how much memory the result takes. It is for an engineer who wants to change the loader or the commit store.

## The pipeline at a glance

The history is read with **one streamed `git log` run per load**, on a thread of its own. The output is parsed into compact batches on that thread, moved over a channel to the main thread, appended to the commit store and pushed into the lane layout one commit at a time. Nothing waits for the whole history: the first batch is small so the first rows appear early, and the window draws whatever has arrived.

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

The code is in [`crates/gitmedussa-core/src/load/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/load) (the loader), [`store/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/store) (the commit store) and, on the application side, [`crates/gitmedussa/src/graph/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/session.rs) (the `Session` that owns a load and its results).

## Starting a load before the window exists

The loader needs no window and no GPUI. `launch` in [`crates/gitmedussa/src/lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs) uses that to overlap the two slowest parts of a start:

1. It reads the settings file (one small file) to learn which tab was active when gitMedussa last closed.
2. If there is such a tab, or a folder on the command line, it calls `Session::start(path, LoadOptions::default())` and attaches the watcher hook, **before** `gpui_platform::application()` runs.
3. Only then does GPUI start, bind the keys, build the menus and open the window. By the time the window's first frames are planned, `git log` has usually produced the first batch, so the rows are waiting for the window rather than the other way round. (`GraphView::start` drains whatever has already arrived before the view's first draw.)

Only the active tab loads at start. Other restored tabs are created but not started; each loads the first time it is shown. A tab opened later with the folder picker starts its load at once, with its view already in place.

## What the loader thread does

`start_load(folder, options, sink)` returns a `LoadHandle` at once and starts the thread `gitmedussa-loader`. In order:

1. **Check Git and open the repository.** `git --version` and the `rev-parse` open run (see [How Git is run](git-process.md)). Nothing else runs in the folder before both pass, so an unchecked `git` never runs there and a folder Git refuses is never read. Then `Opened(RepositoryInfo)` is sent. The application's sink runs its `OpenedHook` here, still on the loader thread, which is how the watcher starts for this repository before the history arrives.
2. **Find the stashes.** In a repository using the files ref format, the reflog file of `refs/stash` is read directly: a few `stat`s and one read, no `git` run. Only in a reftable repository does the loader ask Git (`rev-parse --show-ref-format`, then `log -g refs/stash`), because there is no reflog file to read.
3. **Start `git log`.** The command, after the global options of every run, is:

    ```text
    git log --no-ext-diff --no-textconv --submodule=short --date-order --date=raw -z
            --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s --branches --remotes --tags HEAD --
    ```

    with `GIT_FLUSH=0`, so Git writes in large blocks instead of flushing after each commit. `--date-order` puts parents below their children, which the lane layout relies on. `--all` is not used, since it would add `refs/stash` and `refs/notes`. `HEAD` is listed so a detached head shows; an unborn `HEAD` (an empty repository) makes Git refuse it, and the run is repeated once without it. Stash commits are extra starting points written to stdin (`--ignore-missing --stdin`), never on the command line, so any number of stashes works.
4. **List the refs in parallel.** A scoped thread, `gitmedussa-refs`, runs `for-each-ref` (and `rev-parse --verify --quiet HEAD^{commit}` only for a detached head) while the log streams. The result is sent as `RefsKnown`, whenever it is ready. The crate guide measured this parallel run as costing nothing measurable against running without refs.
5. **Parse and send batches.** Described below.
6. **Finish.** `Finished { total, stashes_unresolved }` goes out after every batch and after the refs. A failure sends `Failed(error)`; the rows already sent stay valid. A load that is stopped sends nothing more.

<!-- decision: When the long-lived `git` process is built (Decided table) -->
Reading the history with one streamed run per load, and keeping long-lived processes for single objects only, is a recorded decision; see the [decision records](../decisions/index.md).

### The events

`LoadEvent` ([`event.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/event.rs)) is the whole protocol between the loader and its owner:

| Event | When | Guarantee |
|---|---|---|
| `Opened(RepositoryInfo)` | once, first | before any batch and before `RefsKnown` |
| `Commits(CommitBatch)` | as the log is parsed | rows follow the rows of earlier batches |
| `RefsKnown(Vec<GitRef>)` | when `for-each-ref` ends | before, between or after batches; never after `Finished` |
| `StashesKnown(Vec<Stash>)` | only when stashes exist, after the batch holding their rows | a later one replaces an earlier one |
| `Finished { total, stashes_unresolved }` | once, last | `total` equals the rows of all batches |
| `Failed(Error)` | instead of `Finished` | rows already sent stay valid |

## Parsing the stream

The output is read in blocks of `READ_BLOCK` (256 KiB). Each commit is six NUL-terminated fields: id, parent ids, author date (seconds and offset), author name, author email, subject. A NUL cannot occur inside a field, so record boundaries are certain whatever bytes a commit message holds. A `FieldReader` splits fields without copying them, and the record parser ([`load/record.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/record.rs)) caps a name or an email at 1,024 bytes (`NAME_CAP`, `EMAIL_CAP`) and a subject at 2,048 bytes (`SUBJECT_CAP`), so a hostile repository cannot make one row huge.

Batching is set by `LoadOptions`:

| Option | Default | Purpose |
|---|---|---|
| `first_batch` | 64 rows | sent as soon as it is parsed, so the first screen fills early |
| `batch` | 4,096 rows | later batches, to keep per-batch overhead low |
| `stash_wait` | 250 ms | how long, in all, rows after a stash may wait for the refs |
| (constant) `PARTIAL_BATCH_AFTER` | 30 ms | a later batch that is not full is sent anyway after this long, so a slow Git still shows progress |

A refresh's comparison load (see below) uses `COMPARE_BATCH`, 512 rows.

## The commit store

A `CommitBatch` ([`store/batch.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/batch.rs)) holds one chunk of history in flat arrays, with nothing allocated per commit:

| Field | Holds |
|---|---|
| `ids: Vec<ObjectId>` | one 20-byte id per commit |
| `rows: Vec<Row>` | one 24-byte record per commit: `time: i64`, `subject_start: u32`, `parent_start: u32`, `author: u32`, `utc_offset_minutes: i16` |
| `parents: Vec<ObjectId>` | every parent id of the batch, one shared array (a commit with one parent costs 20 bytes here) |
| `subjects: String` | every subject of the batch, one text buffer |
| `author_base`, `author_text`, `author_starts` | the author name and email pairs new since the batch before; authors are numbered once per load |

The vectors are trimmed to size on the loader thread. Appending a batch to the `CommitTable` ([`store/table.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/table.rs)) moves it in without copying or parsing it again. A row (a `RowIndex`, a `u32`) is found by binary search over the batches, and reading it (`CommitView`) allocates nothing. There is no map from every commit id to its row.

**Labels** (the branch, tag and stash badges of a row) are kept apart in [`store/labels.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/labels.rs): the refs are sorted by target commit, only the ref targets (hundreds, not 100,000) are hashed, each arriving row is looked up once, and a row's labels are one slice. A ref whose commit has not arrived yet simply waits in the table. That is why `RefsKnown` can arrive before, between or after the batches.

**Memory.** The module documentation estimates about 100 bytes a commit at 100,000 commits: 20 for the id, 24 for the record, 20 to 24 for the parents, plus the subject. The crate guide measured 10.99 MB for 100,000 commits (110 bytes a commit, in 26 batches) on the benchmark data, at a date it does not give; that is a component measurement, not part of the official benchmark. The lane layout adds its own few bytes a row (see [Graph layout](graph-layout.md)).

## On the main thread

`Session` owns the `LoadHandle`, the receiver, the `CommitTable`, the `LaneLayout` and a `LoadStatus` (`Loading`, `Finished`, `Failed` or `Stopped`). The loader's sink is one line, `tx.unbounded_send(event).is_ok()`, so the loader never waits for the window.

`GraphView::start` first calls `drain_now` (so rows that arrived before the window existed are in its first frame), then starts a foreground drain task that polls the channel. Each wake-up applies **every** queued event and notifies the view **once**:

- `Commits(batch)`: `store.append(batch)`, then `layout.push_commit(id, parents)` for each new row, in order. The layout is incremental, so each push is a few tens of nanoseconds and never revisits earlier rows.
- `RefsKnown`: the refs (plus a ref for each known stash) go to `store.set_refs`, and the head text is taken from them.
- `StashesKnown`: the stash list replaces the previous one and the stash labels are rebuilt.
- `Finished` or `Failed`: the status changes and the task stops polling.

Painting then asks the layout for the visible rows only (see [Graph layout](graph-layout.md) and [Interface layer](ui-gpui.md)).

## The first quarter second

![Timeline from launch to the first rows on the 100,000-commit benchmark repository](../assets/diagrams/open-repository-light.svg#only-light)
![Timeline from launch to the first rows on the 100,000-commit benchmark repository](../assets/diagrams/open-repository-dark.svg#only-dark)

The picture puts the official 0.5.1 benchmark figures for a warm start on the maintainer's M1 Pro, with the 100,000-commit synthetic repository, on one time axis (medians of 10 launches, one official run): the process reaches `main` after 6.6 ms; the first frame is presented 216.9 ms after launch (210.3 ms after `main`); the first frame with commit rows is presented 217.5 ms after launch (worst of the 10 runs, 242 ms). The loader's own timings below the axis come from a different, older measurement recorded in the crate guide, on a machine under some load (`Opened` about 20 ms, `RefsKnown` 37 to 40 ms, the first batch of 64 rows 68 to 72 ms after `start_load`, on a repository with a commit-graph file). They are drawn from `main` for orientation only and are not part of the official run.

What the timeline shows is that **the window, not Git, is the long pole**: the first batch is parsed well before GPUI has opened the window and presented its first frame, so it waits in the channel and is drained into the first frames.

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
    L->>R: start the refs thread
    R->>G: for-each-ref
    L->>G: git log -z (streamed)
    G-->>L: first records
    L-->>M: Commits, first 64 rows (queued)
    R-->>M: RefsKnown (queued)
    M->>M: drain_now, append and push_commit
    M->>M: first frame with rows
    G-->>L: rest of the history
    L-->>M: Commits, 4,096 rows each
    L-->>M: Finished
```

The exact interleaving of the queued events with the window's start varies from run to run; the diagram shows the order on the loader's side, which is fixed, and the usual case on the window's side.

<!-- decision: Milestone 1 never writes into a repository (Decided table) -->
A repository without a commit-graph file is much slower to its first batch, because Git must walk the history before it can print in date order: the crate guide measured the first 64 rows at 529 to 531 ms without the file, against 62 to 67 ms with it. gitMedussa never writes the file itself. For a repository of at least 10,000 commits without one, it shows a hint with the command `git commit-graph write --reachable`. See the [decision records](../decisions/index.md).

## Stashes in the history

A stash is a commit with two or three parents: the commit it was made on, a helper commit for the index, and possibly one for untracked files. Shown as Git stores it, a stash would draw two extra lanes for helpers nobody asked to see. The loader turns each stash into **one row with one parent**, the commit it was made on, and hides its helpers, under one rule ([`load/stashes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/stashes.rs)): everything a load without stashes would show is shown by the load with them, as the same rows in the same order with the same parents. In detail:

- A start whose commit a ref, `HEAD` or another row names is an ordinary row with all its parents.
- Another start with two or three parents is a stash when its second parent's only parent is its first parent, and its third parent, if any, has none. That is decided once the refs are known; rows after a stash wait for them at most `stash_wait` (250 ms) in all.
- If the refs come too late, fail, or hold an entry that is not a commit, nothing is hidden in this load and `Finished` carries `stashes_unresolved: true`. The rows are then the plain history, helpers included.
- Records from a stash on are held back until its helpers' records have arrived, at most 1,024 of them; a stash whose helpers are not there by then is not a stash.

While `stashes_unresolved` is false, the rows and the stash list are a function of the repository alone: no decision depends on thread timing, batch size, or which of the refs and the log finish first.

## Reloading and comparing

When the watcher reports a change, the refresh planner ([`refresh/plan.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/refresh/plan.rs)) decides what the history needs, in one of three modes:

| Mode | Used when | What happens |
|---|---|---|
| `Skip` | only working files, the index or an in-progress operation changed | the history is not read |
| `IfRefsDiffer` | the window's catch-up (the window came back after the watcher may have missed changes) with nothing else heard | the refs are read alone; the history is loaded only if they differ from the refs the graph was built with |
| `Compare` | refs or the stash changed, a rescan, no working watcher, or an earlier comparison owed | a second, comparison load streams the whole `git log` again in batches of 512 rows and compares each with the rows shown, keeping none of it |

The comparison ends in a `Checked` result ([`graph/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/session.rs)): `Labels` (the history is the same row for row, so only the labels and stash list are replaced), `Rebuild` (the first batch differs, so the comparison load simply becomes the new ordinary load), `Restart` (it differs after rows were dropped, so a new load is started), `Retry` (the load says nothing may be built from it, as when its stashes were left unresolved; the view stays and the next refresh compares again) or `Failed` (the view stays). The graph is rebuilt only when something differs. How changes are detected and scheduled is on the [Watcher](watcher.md) page.

## Search over the loaded history

Commit search ([`store/search.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/search.rs), driven by [`graph/search.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/search.rs)) runs over the `CommitTable` on the main thread, without Git. The query is folded once; each step looks at up to 512 rows (`STEP_ROWS`) and about 32 KB of text (`SLICE_BYTES`), and the view spends one slice of about 500 µs (`SLICE`) per frame, only while the search is behind. A search therefore never blocks a frame, and it follows a load that is still streaming: rows that arrive later are searched as they come.

## Stopping

`LoadHandle::cancel`, dropping the handle, or a sink returning `false` stops a load: every `git` run of the load is killed, the thread ends, and no further event is sent. Closing a tab, opening another folder in it, or a refresh that replaces the session all go through this. Each tab has its own load and session; loads of different tabs share nothing.
