# The "Uncommitted changes" row of the file history

How the history screen shows a file's uncommitted changes, where its state comes from and how its reads are stopped (iteration 5, package 4). An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0108](../../decisions/adr/0108-read-a-files-history-with-git-log-follow.md). Moved whole from "Iteration 5 (package 4): the \"Uncommitted changes\" row of the file history" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

What the user sees is in the
[design note](../../design/notes/history-uncommitted-row.md) and the [design records](../../decisions/design/index.md).
The choices below are the package author's working choices.

**Modules.**

- `history/uncommitted.rs`: pure. `file_of(snapshot, path)` says whether the file has uncommitted
  changes and builds the request. No GPUI, no Git.
- `main_window/history_uncommitted.rs`: the owner of the row, an entity kept alive by the page's
  history subscription (`attach`, called once from `open_file_history`).
- `HistoryView` gets only small additions: the strip of the extra row, the event
  `ShowUncommittedInGraph`, and a fix in `set_extra_row` (see below).

**No core piece.** The diff is a `WorkTreeFileRequest` of the side `Unstaged` whose old side is
`HEAD`'s blob and mode, and whose new mode is the file on disk's (0 for a file gone). The core
already reads the new side of such a request from disk, with the size limit, the binary check, no
symlink followed and no filter run; a core test
(`a_request_with_the_head_blob_as_old_side_is_head_against_the_disk`) pins this.

**The state comes from the panel.** `file_of` reads the snapshot of the uncommitted-changes panel,
which the automatic refresh keeps current, so the row asks for no status run. `HEAD`'s side is the
staged entry's old side, else the unstaged entry's (the index is `HEAD`), and for a conflict the
"ours" side, which is `HEAD`. A staged rename gives `HEAD`'s side under the old name only; the
request keeps that blob and reads the disk under the NEW name (`UncommittedFile.renamed_to`),
which needs no core change because the request names the old side by its blob. The row's strip
says "Renamed to <new path>" through `HistoryView::set_extra_detail`; a new name that is gone
from the disk, or an old name back on disk, is read under that name without a rename. A file
staged for deletion and back on disk counts as on disk also when the status lists it inside an
untracked folder (`dir/` as one item). The panel keeps 1,000 entries of each list, so a file past
that has no row.

**What follows the refresh.** The owner subscribes to the panel's `StatusApplied` (sent on every
read, changed or not) and to the screen's `HistoryEvent`. The row is set with `set_extra_row`;
while the row is selected the diff is read again on every `StatusApplied`, with no loading state,
and a document equal to the one shown (`same_document` of the graph's working-file diff) is not
applied.

**Stopping.** `WorkTreePort::diff_stoppable(request, origin, &Stop)` is a new default method (it
calls `diff`); `RealWorkTree` overrides it. It takes a ticket from the object reader's canceller
and registers the canceller with the `Stop`: a stop that comes while the diff still runs `git
config` and `git check-attr` makes the reader refuse the requests that follow, and one that comes
later kills the `cat-file` that a blocked read waits on. For this the core's `on_disk` now keeps a
ticket the caller gave the reader (it used to take its own, after those runs, which made an early
stop lost; the core test `a_cancel_before_the_reads_start_refuses_them` and the window test
`a_stop_that_comes_while_the_read_is_starting_leaves_no_process` pin it). The screen's stop hook,
a newer read and a selection of a commit call the `Stop`. The read has a thread of its own
(`history-uncommitted-diff`), not the shared pool, because it can wait long on Git. A
reader is for one call: `work_tree_diff` keeps a ticket that is on the reader, so a reader
reused after a cancel refuses the next diff (the port makes a reader for each call). The two
short runs (`git config`, `git check-attr`) are not killed by a stop: they end by themselves and
the answer is dropped. A `git` that stays silent in those runs is left to the window's silence
watchdog, which is the author's reading of the core's documentation and was not run for this row.

**A fix in the screen.** `set_extra_row(None)` while the extra row was selected moved the
selection in the model but did not update the strip, the diff or the event. It does now. When
no commit row is there to move to yet, the pane is cleared (it said the old diff).

**The File side (package 6, when merged).** The owner reads the row's diff on every refresh while
the row is selected, also while the File side is the one shown. This is a small cost, accepted
for now: the owner does not know which side is on screen.

**Tests.** `tests/history_uncommitted.rs` (real repositories, real `git` through the stand-in),
`tests/history_uncommitted_stop.rs` (the stand-in hangs `cat-file`; the process of the row is
found by its beat file), `tests/history_extra_row.rs` (the screen's part, with a hand for Git).
`RealWorkTree::with_program` lets a test put the stand-in in place of `git` for the work tree.
