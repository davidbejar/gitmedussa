# The File view and the blame gutter

How the File view of the history screen is built and stopped, when blame starts, and what it costs in memory (iteration 5, package 6). An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0109](../../decisions/adr/0109-stream-blame-with-git-blame-incremental.md). Moved whole from "Iteration 5 (package 6): the File view and the blame gutter" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

How the File view is built and stopped. What the user sees and how it differs from the mockup is in
the [design note](../../design/notes/file-view-and-blame.md) and the [design records](../../decisions/design/index.md).
The choices below are the package author's working choices unless a decision is named. The core's
blame (`BlameRun`, `BlameModel`) is described in "Blame in the core (iteration 5, package 3)".

**Modules** (`crates/gitmedussa/src/history/file_view/`).

- `words.rs`: every sentence, age, tooltip and colour rule as pure functions. No GPUI.
- `index.rs`: where each line starts and how wide the widest is (the core's `LineIndex`, four bytes a
  line), built once, off the foreground thread.
- `source.rs`: the `FileSource` trait, the messages (`FileMessage`) and the real source. A test puts
  a hand in its place and sends messages in any shape.
- `view.rs`: `FileView`, the state machine. `body.rs`: the elements (the lines in view, the gutter,
  the strip, the panels). `controls.rs`: "Show blame" in the header. `points.rs`: timing points.
- `main_window/history_file_view.rs`: the window's side: the source, the sink, the clock and the
  feeding of the automatic refresh to the view of the open screen. It adds about 4 lines to
  `history_slot.rs`.

**Which thread runs what.**

- The foreground thread owns the view, the text, the index and the blame model. One task drains the
  view's channel and applies everything that is waiting as one update and one draw (`receive`
  per message, one `notify`).
- `file-view-text`: one thread with one long-lived `git cat-file` (an `ObjectReader`), for the text
  at a commit; the file on disk is read by the thread itself. The thread builds the line index. It
  is made by the first read, not by opening the screen.
- `file-view-blame`: one thread for each blame run, which runs `git blame --incremental` and sends
  batches. At most one run goes at a time.
- Nothing that grows with the file runs in a frame: a frame builds the lines that meet the viewport
  (a position in `f64` pixels, the diff view's `ScrollState` and scrollbars), reads each from the
  index and shapes only those.

**The stop contract.** Every `git` process of the view ends with the screen, and with whatever made
it stale.

- `FileSource::stop_blame` kills the run in flight. It is called when the selection moves, when the
  Diff side is shown, when "Show blame" is turned off, when the user presses Stop, when a switch
  changes (a new run replaces the old), and when a batch cannot be applied.
- `FileSource::release_text` drops the text worker: its thread ends and its `cat-file` is killed. It
  is called when the Diff side is shown, so a screen that is not showing a file holds no extra
  process or thread. The next read makes them again.
- `FileSource::stop` is the screen's stop hook (`HistoryView::add_stop_hook`, which runs it once
  when the screen is stopped by any way of closing, and when it is dropped). After it nothing starts.
- A `Stop` (the history screen's, `register`) holds the kill of the blame process; a kill registered
  after the stop runs at once, so a stop that comes while `git` is starting kills it. A worker whose
  receiver is gone ends the run too.
- Messages carry numbers. A text answer is shown only when its job number is the latest; a blame
  message only when its run number is the run that goes and has not ended. A newer text request
  cuts the read of the one before only when that has stalled for 100 ms (as in the history screen),
  so quick selections do not start a `cat-file` each.
- Proof: `tests/file_view_stop.rs` runs a real repository with the stand-in `git` (mode
  `hang-blame` or `hang-cat-file`) and looks for processes that still beat after closing the screen,
  closing the tab, selecting another row, showing the Diff side, turning blame off, Stop, and
  changing a switch. It runs on Windows too (the stand-in is a Rust program). Run `cargo build -p
  gitmedussa --examples` first.

**When blame starts.** The text arrives; the frame that shows it is built; after that frame was
presented (`cx.defer` from the render) the view starts the run, after 200 ms when the cause was a
selection (so that a quick walk down the list starts one run) and after 1 s when it was the
automatic refresh. "Show blame" and the switches start at once once the text is shown. A run is
identified by the text's generation and the switches in effect (`copied` implies `moved`): the same
key never starts twice, so a stopped run is not resumed and a refresh that finds the same bytes
restarts nothing.

**Refresh and throttling.** The page's `UncommittedPanel` emits `StatusApplied` for every status it
reads. The window sends it to `FileView::work_tree_changed`, which does nothing unless the File side
shows the file on disk. It then reads the file again; if a read is in flight, one more is queued
after it. If the bytes are the same nothing changes; if not, the new text replaces the old with the
scroll position kept, the gutter is cleared and, only when blame is on, a run starts after 1 s.

**Memory per open view, and when it is freed.** The text bytes, four bytes a line for the index and,
with blame on, one blame model: four bytes a line plus about 40 bytes for each commit's run and the
commit table (the core's figure is about 47 bytes a line). For the measured file of 13,462 lines
and 2,815 commits, the test counts about 0.37 MB for text, index and an empty model, and the model
filled for the whole file is about 0.6 MB. One model is held at a time. The text and the model are
freed when the Diff side is shown, replaced when another file is shown, and dropped with the screen.
The view holds the whole text: a file at the size limit is a few MB.

**The key context and its bindings.** The File view is one element with the key context `FileView`
and its own focus handle; `bind_file_view_keys` (called at start-up with the other bindings) binds up,
down, page up, page down, home and end in that context. When the File side is shown the next frame
gives it the keyboard. Escape is not bound there: it reaches the history screen's own context and
closes the screen. The history list's keys act only when the list itself has the keyboard (a click
on a row gives it back).

**Seams.** `FileViewEnv { source, points, clock }`; `MainView::set_file_view_source`,
`set_file_view_points`, `set_file_view_clock`, `history_file_view()`. `FileView::set_blame(bool)`
is for package 8 ("File blame" opens with blame on). `FileView::receive` takes a message as if the
source sent it (tests).

**Timing points** (`FilePoint`, armed through `set_file_view_points`; nothing is read while no sink
is armed): `TextShown`, `FirstBlameShown`, `BlameComplete`. Each is told from a frame that has been
presented.

**Working choices.** The tooltip is built when shown. The blame model is replaced by a new empty one
whenever a run starts, so one model is held. The stand-in `git` has a `hang-blame` mode. A text
reader is not kept while the Diff side shows.

**Limits.**

- The whole text of a file is held. The size limit of the diff view bounds it.
- The gutter shows an entry at the first line of a run only.
- Run-level behaviour on a real Windows window was not looked at; the tests ran on CI.
