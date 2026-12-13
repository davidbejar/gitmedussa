# The pinned blame entry and the Uncommitted changes row as a real row (fix round 0.5.1, package 8b)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the pinned blame entry and the "Uncommitted changes" row as a real row (fix round 0.5.1, package 8b). Records this note serves: [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](../../decisions/design/0125-pinned-blame-entry.md), [DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line](../../decisions/design/0126-uncommitted-row-real-row.md).

Decisions 9b and 9c of the maintainer (2026-12-12). Everything below that is not said to be
decided is a working choice of the package's author.

- **Pinned entry (decided: the entry stays at the top).** With blame on, when the first line of a
  run is above the top edge of the body and the run still covers the line at the top, the run's
  entry (author, age, short hash, avatar, band, background) is drawn at the top of the gutter. It
  is the normal entry's element, with the same tooltip and the same click (it selects that commit
  when it is a row of the list). Its first line must be cut by the top edge, not only gone: at the
  moment a run's first line is exactly at the top its own entry shows and nothing is pinned.
- **Push-out (working choice: exact push-out built).** The next run pushes the entry up as it
  comes within one line of the top, so the entry slides out as in a sticky header. The last run is
  pushed out by the end of the file in the same way. The arithmetic is `file_view/pin.rs`: pure,
  one lookup of the run of the top line (the blame model's search among its runs), no allocation,
  no walk over the file. The rows built per frame are the same as before.
- **No pinned entry** for a top line blame has not reached (it appears when its result arrives,
  without a scroll), with blame off, on the Diff side, and where a notice replaces the text. A
  "Not committed yet" run pins too.
- **Looks (not seen on a screen).** The pinned entry has a 1 px line under it, in the border colour,
  so that it reads as laid over the lines. The line numbers and the code are not covered, only the
  gutter. The hot run under the pointer follows the pointer's line, so while the pointer is over
  the pinned entry the highlight may be on the run of the line behind it.
- **Follow-up: the pin takes the mouse.** It blocks the mouse behind it except the wheel
  (`block_mouse_except_scroll`), so one click is one action and one hover builds one tooltip; the
  wheel over it still scrolls the body. As built, the pin looks like a block's first line (entry
  shown) and draws no boundary mark above it, since it sits at the very top of the body (the painted
  pin says `boundary: false`, and a test pins it for a block that does not start the file).
- **Gutter width.** The pin takes the gutter's width from the same place as the rows (`GUTTER_W`
  through the frame's `gutter_w`), so a later change of how that width is set reaches it.
- **The Uncommitted changes row (decided: a real row).** It has the height and columns of a commit
  row: a marker where the avatar is, the title "Uncommitted changes" in the title's style, a
  second line in the detail style, and no hash. Selection, hover, click and keys are unchanged.
- **The marker (working choice).** A dashed circle of the avatar's size (28 px), 2 px dashed
  border and the word "WIP" in bold monospace (8.5 px), both in the accent colour: the graph row's
  "WIP" tag in the shape of the avatar. The snake head is not drawn here.
- **The detail line (working choice).** "On disk · not committed" as one fixed text. The
  history screen is given only the row's label and note by its owner, and holds no counts of staged
  or unstaged lines, so nothing more is said and no `git` run is started for it. The counts could
  be added later by the window (`main_window`), which has them.
