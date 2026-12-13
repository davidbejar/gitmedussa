# Fix round 0.5.1 (package 5): the dividers of the file history screen, as built

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the dividers of the file history screen (fix round 0.5.1, package 5). Records this note serves: [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](../../decisions/design/0119-draggable-dividers.md), [DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](../../decisions/design/0120-divider-limits.md), [DES-0130: Open: should the blame gutter's default width (216) grow?](../../decisions/design/0130-open-blame-gutter-default-width.md).

Maintainer decisions of 2026-12-12 (decisions 3 to 5 of the round): the list of commits and the
blame gutter get a draggable edge, each with a minimum and a maximum, a double-click puts it back
to its default, a window that is too narrow shows less and keeps the saved size, and the sizes are
saved in the settings file, one set for all tabs. The rest below is the author's working choices,
not decisions.

- The list's edge is the shared divider (`layout.history_list`), on the inner edge of the list,
  between it and the Diff / File view. Default 304 (its width until 0.5.0), minimum 220, maximum 560.
  The Diff / File view keeps at least 320 when the row allows it, and a drag never takes more.
- The gutter's edge is the shared divider (`layout.blame_gutter`), one strip over the body of the
  File view, which does not scroll, never one per line. Default 216 (its width until 0.5.0),
  minimum 140, maximum 400. The code keeps at least 160 past the gutter and the line numbers. The
  strip is part of the text body, which is drawn only with the text shown and blame on: with
  blame off, on the Diff side (the File view is not drawn at all) or when a notice replaces the
  text, nothing draws it. The gutter keeps its width in a short File view as a drawn size only;
  the saved size is not touched. The strip covers the last 6 pixels of the gutter, including its 3
  pixel colour band, so the band has no tooltip or click of its own there.
- The row's length is handed down, not measured: the main window gives the history screen the
  centre's width each frame (one line in `MainView::render`, next to the graph's), the screen gives
  the File view the width it keeps for it, and the File view reads it, the window's sizes and the
  saved gutter width once per frame, not per line. A screen drawn with no length given (no window
  of ours) cuts nothing and has no room limit. The window's `Entity<Sizes>` reaches the screen at
  construction (`HistoryEnv::sizes`).
- What an entry shows at a width (`file_view/gutter.rs`): the avatar and the short hash always;
  the author name is what stretches and is cut with an ellipsis, so it gives way first; the age is
  hidden when the author would keep less than about 56 pixels, that is below 207 pixels
  (the sum of an entry's parts: padding, avatar, gaps, the room of an age and of a hash, the
  band). At the default 216 the age shows as it always did. At 400 the author has about 250 pixels.
  The pinned entry is the same element and follows the same width.
- Not done: the look of the strip (its hover line) is package 4's; nothing was looked at on a
  screen.
