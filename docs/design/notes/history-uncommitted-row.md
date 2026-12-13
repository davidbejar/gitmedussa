# The "Uncommitted changes" row as built (iteration 5, package 4)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the "Uncommitted changes" row of the file history (iteration 5, package 4). Records this note serves: [DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD](../../decisions/design/0102-history-uncommitted-row.md), [DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line](../../decisions/design/0126-uncommitted-row-real-row.md).

What was built against the decision "Uncommitted changes row" above. The working choices were made
by the package's author; none was asked of the maintainer.

- **The row.** One first row, "Uncommitted changes", above the "Show N later commits" line and the
  commits (it is the newest state of the file, so it is first). It is there when the file under
  the name the history was opened with differs from `HEAD`: a staged edit, an unstaged edit, both
  (one row, one diff of both together), a deletion on disk, a file staged for deletion, a conflict
  (against `HEAD`). It is not there for a clean file, for an untracked name with nothing at
  `HEAD`, or for a file that was renamed after the start commit (names are not followed
  forward). A rename that is staged and not committed yet has a row under the old name, and
  the row says what happened: its strip reads "Renamed to &lt;new path&gt;", and its diff is `HEAD`'s
  file under the old name against the file on disk under the new one (so a pure rename shows
  that nothing differs, and a rename with an edit shows the edit). The History button and the
  row icon open the history of such a file under the old name, the name at `HEAD`, so this is
  where users land. If the new name is then gone from the disk, the row is a deletion again.
- **Whatever the start commit.** The row does not depend on where the history started or on
  whether the start is on the checked-out branch: it is about the file at `HEAD` and on disk. This
  differs from "Show N later commits", which appears only on the checked-out branch.
- **Its diff.** The product's diff view with its option bar: "Ignore whitespace", the size limit
  with "Load anyway", and the refusal of binary files work as for a working file in the graph. The
  old side is `HEAD`'s file, the new side is the file on disk. A file that uses a filter driver or
  a `working-tree-encoding` shows the same quiet line as in the graph.
- **The strip.** The row has its own strip: "Uncommitted changes", the words "The file on disk
  against HEAD", and "Show in graph". That button closes the history and selects the graph's
  uncommitted-changes row, scrolled into view. The button is always drawn on this strip: the graph
  has its row whenever this row exists, because both come from the same state.
- **The automatic refresh.** When the work tree changes while the history is open, the row appears
  or goes, or its diff is read again, without moving the list, the selection or the scroll
  position. If the row goes while it is selected, the first commit row is selected. A refresh
  that finds nothing new leaves the diff view as it is.
- **Known limits.**
  - A file that is staged and then edited back to `HEAD`'s content still has a row, because the
    status does differ, and its diff says that nothing differs.
  - The same holds for a file taken out of the index with `git rm --cached` and left on disk with
    the content `HEAD` has: the status lists a deletion and an untracked file, the row is kept,
    and its diff says that nothing differs.
  - A file whose only change a clean filter hides (the filter rewrites the edit away, so the
    status does not list the file as changed) has no row. A file that the status does list and
    that uses a filter has a row, and its diff says that the file uses a filter.
  - A file past the first 1,000 entries of the staged or the unstaged list (the panel keeps no
    more) has no row.
  - Once package 6's File side is shown, the row's diff is still read in the background while
    the File side is on screen. It is a small cost (one read of one file on each refresh while
    the row is selected), and it is accepted.
