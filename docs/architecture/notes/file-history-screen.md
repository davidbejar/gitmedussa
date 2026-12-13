# The file history screen

Where the file history screen lives, which thread runs what, how every run is stopped, and the seams later packages use (iteration 5, package 5). An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0059](../../decisions/adr/0059-cancel-a-git-read-only-after-it-stalls.md), [ADR-0108](../../decisions/adr/0108-read-a-files-history-with-git-log-follow.md), [ADR-0108](../../decisions/adr/0108-read-a-files-history-with-git-log-follow.md). Moved whole from "Iteration 5 (package 5): the file history screen" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

Where the screen lives, who runs what, and the seams the next packages use. What the user sees and
how it differs from the mockup is in the
[design note](../../design/notes/file-history-screen.md) and the [design records](../../decisions/design/index.md).
The choices below are the package author's working choices unless a decision is named.

**Modules** (`crates/gitmedussa/src/history/`).

- `model.rs`: the list as pure state (items, rows, the selection by commit id, the later line, the
  extra row). No GPUI, no threads.
- `chunk.rs`: the rows, in chunks of one record per row and one byte buffer of text.
- `text.rs`, `list.rs`, `strip.rs`: the words, the rows as elements with a text cache of 512 rows,
  and the strip and banner.
- `sides.rs`: the two blobs of a row, found by walking the commit's trees.
- `source.rs`: what the screen asks of Git and how it is stopped. The real source runs Git; a test
  puts a hand in its place and sends messages in any shape.
- `diff_pane.rs`: the diff view and the worker of the diff for the row shown.
- `view.rs`: the screen (`HistoryView`). `points.rs`: the benchmark's timing points.
- `main_window/history_slot.rs`: opening, closing and the events, in the window.

**Which thread runs what.**

- The foreground thread owns the screen, the model, the pane and the text cache. One task drains the
  screen's channel and applies everything that is waiting as one update (`apply`), so a burst of
  batches is one change of the screen and one draw.
- Three threads of the real source read Git: `file-history-log` (the earlier history),
  `file-history-later` (the ancestor check, then the later commits) and `file-history-sides` (one
  long-lived `git cat-file` for the whole screen). The two log threads convert each batch of the
  core to a chunk, so the conversion is off the foreground thread.
- The diff itself is read by a worker of the screen's own (the details worker the window starts for
  a page), asked for the row's `FileRequest`. Its replies come back on a channel that a second task
  drains.

**The tree walk.** A row knows its commit, first parent, status and paths, not the blobs. The
sides job walks the commit's tree and then each folder of the path with one `cat-file` reader, and
the same for the parent (or the old path of a rename or a copy). It is exact for every status. The
answer carries the job number and is shown only when it is the latest job of the screen.

**The stop contract and its layers.** Every run of the screen is stopped when the screen is closed
(Escape, the X, "Show in graph"), replaced, or dropped with its tab or window.

- `HistoryView::stop` calls `HistorySource::stop`, then the stop hooks registered on the view; the
  view's `Drop` calls `stop`. The window's `drop_page_history` and the page's `close` use them.
- A `Stop` (`source.rs`) holds the kills of the processes of a worker. A worker registers each kill
  when it starts the process; a kill registered after the stop runs at once.
- The core's `FileLogCancel` kills the `git log`. The ancestor check is registered with the same
  cancel before it is waited for (see the seam below), so closing during a slow `merge-base` ends
  the wait and kills it.
- A newer selection cuts the read of the one before only when that read has stalled for 100 ms
  (`ObjectCancel::cancel_if_stalled`, as the details worker does), and a stale answer is dropped by
  its job number. Quick selections therefore do not start a `cat-file` each.
- The stop tests (`tests/history_stop.rs`) use a stand-in `git` written in Rust
  (`examples/history-stand-in-git.rs`), so they run on Windows too, with no `ps`. Run `cargo build
  -p gitmedussa --examples` before `cargo test --test history_stop` (a test target does not build
  examples). Proof on Windows is the CI run.

**One update per drain; selection by id.** The selection is a commit id (or the extra row). A row
click, a key and the later line all go through the model, which keeps the id; the row index is only
a cache moved when rows are added above. Items put above a scrolled list move the scroll offset by
as much, so the screen does not move; at the top nothing is changed.

**The text cache.** The text of a row (subject, second line, short id, initials) is built when the
row first comes into view and kept for 512 rows, so a frame builds no string for a row seen before.

**Memory.** A chunk is sized exactly (`shrink`) and a path that repeats is stored once. A realistic
row (author 18 bytes, subject 68, path 69) takes 158 bytes; before the change it was 264. 100,000
rows are about 15.8 MB (the rows' chunks only).

**Seams for the next packages.** All are on `HistoryView`, which `MainView::history_view()` gives.
`MainView::open_file_history(path, start, kind, window, cx)` is the one way in and does not change.

- `set_extra_row(label, note)` puts a row above everything ("Uncommitted changes", package 4).
  `select_extra` and `select_commit(id)` select as a click does.
- `HistoryEvent::SelectionChanged(HistorySelection)` says what is selected: `Extra`, or `Commit`
  with the id, the first parent, the status, the path and the old path (`SelectedCommit`).
- Package 4's own diff: while the extra row is selected, `show_extra_document(document)` puts a
  `DiffDocument` in the diff view, with the controls alive. Their events come back as
  `HistoryEvent::ExtraDiff(DiffEvent)` for the owner to answer. Or `show_extra_request(header,
  request)` has the screen's worker read a `FileRequest`, and the screen answers "Load anyway",
  "Ignore whitespace" and "Compute MD5" itself. Both give false when the extra row is not the
  selection.
- Package 6: `set_file_view(view)` shows the Diff / File switch and the File side;
  `set_header_extra(view)` puts the blame switches in the header. The list keys act only when the
  list has the keyboard, so the File view takes its own keys (Escape still closes the screen).
  `add_stop_hook(hook)` runs `hook` once when the screen is stopped, by any way of closing or by
  `Drop`, so that the File view's runs end with the screen.
- The core's seam for this package: `FileLogCancel::new()` and `FileLogRun::start_later_with(repo,
  request, &cancel)`. `start_later` is `start_later_with` with a new cancel. The ancestor check is
  registered with the cancel before it is waited for, and a cancel made before the call starts no
  process. A cancelled check is `Error::Cancelled`.

**Working choices.**

- A diff that the page is asked to show closes the history. "Show in graph" closes it and clears
  the diff that was underneath. This keeps one thing on the right side of the page.
- `HEAD` is read once, when the screen opens, from the graph's refs (the ref that is the head or is
  checked out). When no ref is known yet, the later run starts once when the refs arrive.
- A failed later run shows nothing: no line and no error.
- A merge is diffed against its first parent; a copy against its source.
- The line "Show N later commits" waits for the earlier run's first row or its end.
- After the search box, the left panel's filter or the finder is left, the keyboard goes to the
  history. Whether focusing the search should close the history is a question for the maintainer.

**Limits.**

- All rows are kept in memory (about 158 bytes each). 100,000 rows are 15.8 MB for the chunks alone; a file with more is
  not expected.
- The later run follows at most 32 moves of the file after the start (the core's cap).
- A start that is not on the checked-out branch gets no later commits.
- One `cat-file` per screen; a very deep path is a few reads per side.
- Stopping on Windows is tested through the stand-in `git`; it has run on CI only.
- Typing in the toolbar search while the history is open filters the hidden graph with no feedback.
