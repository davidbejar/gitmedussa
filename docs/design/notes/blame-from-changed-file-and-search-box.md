# File blame from a changed file, and the search box over the history, as built (fix round 0.5.1, package 8a)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers "File blame" from a changed file and the search box over the history (fix round 0.5.1, package 8a). Records this note serves: [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](../../decisions/design/0124-blame-from-uncommitted-opens-uncommitted-row.md), [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](../../decisions/design/0127-search-closes-history.md).

Decided by the maintainer (2026-12-12, fix round 0.5.1, decisions 9a and 9d):

- "File blame" on a file of the uncommitted changes panel opens the file history with the
  "Uncommitted changes" row selected, on the File side, with blame on. The file on disk shows with
  its "Not committed yet" lines.
- Focusing the toolbar's search box while a file history is open closes the history first, as
  Escape does. The search then works on the graph that comes back.

As built:

- The menu's "File blame" for a work tree file calls `MainView::open_file_blame_uncommitted`. For a
  commit's file it still calls `open_file_blame`, which selects that commit. "File history" from an
  uncommitted file is not changed: HEAD's commit stays selected on the Diff side, with the
  "Uncommitted changes" row above it. Items that the one `history_path` rule turns off stay off.
- The screen is opened with `HistoryEnv::uncommitted_first`. The first selection is then held
  back in the list model until the owner of the row has the answer. The owner answers from the
  status the panel holds (`HistoryView::uncommitted_answered`): the row is selected if the file
  differs, else the first commit is selected as before. So HEAD's commit is never selected first,
  and no text read, blame run or diff of it starts. The tests count what the hands of the history
  and of the File view are asked: none for HEAD before the answer.
- Working choices, not decisions of the maintainer: (1) while the panel has no state yet (its
  first read has not been applied), the list waits, with nothing selected; (2) if the earlier run
  ends and the answer never came, HEAD's commit is selected, so the screen is never left with no
  selection; (3) a window with no work-tree port answers "no row" at once.
- The search box closes the history from two places: the search shortcut and command, and a frame
  that finds the box has the keyboard when the last frame did not (a click). A history opened while
  the box has the keyboard is left open, because it takes the keyboard on open. The history's
  runs are stopped by the existing rule. The finder (Cmd+P / Ctrl+P) is not changed: it opens over
  the history and the history stays open behind it. Its command "Search commits" sends the same
  `FocusSearch` action as the shortcut, so it closes the history as well (not tried by hand).
- Not seen by eye: both changes were tested headless only.
