# Fix round 0.5.1 (package 3): the shared divider, as built

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the shared divider (fix round 0.5.1, package 3). Records this note serves: [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](../../decisions/design/0119-draggable-dividers.md), [DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](../../decisions/design/0120-divider-limits.md), [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](../../decisions/design/0121-sizes-saved-one-set.md), [DES-0133: Open: should dividers stay invisible at rest, or show an always-visible line?](../../decisions/design/0133-open-divider-look.md).

What the maintainer decided on 2026-12-12 (question dialog): the side panels, the list of commits
in the file history, the blame gutter and the graph's columns get dividers that can be dragged;
each has a minimum, a maximum and a default; a double-click on a divider puts it back to its
default; a window narrower than the saved sizes allow shows the panels narrower and does not
overwrite the saved sizes; the sizes and the collapsed panels are saved in the settings file, one
set for all tabs, and kept across restarts. This package builds the part they share and converts
the one divider that existed in the way it is told here: the left panel's edge.

## Decided by the maintainer.

- Dragging, minimum and maximum, the double-click that puts a divider back to its default, shrinking
  to fit without overwriting, one saved set for all tabs.

**Working choices of the package's author** (none was asked, each can be changed).

- The hit area is 6 points wide, inside the pane along its inner edge, so it never lies on the
  flexible part (the left edge's width and place since iteration 1). The cursor is the column
  resize cursor, and it stays so while dragging.
- The edge is tinted on hover as before, and now also while it is held, because the toolkit takes
  the hover look off during a drag.
- The edge follows the pointer: the size is the distance of the pointer from the pane's outer
  edge, not a sum of movements, so a drag that ends at the limit and comes back does not drift.
  At a scale factor of 1.25, 1.5 or 1.75 the boxes lie on whole device pixels, so the edge can be
  one device pixel off the pointer.
- A drag never takes the room of the flexible part: the pane may grow only up to what the row
  leaves after the flexible part's minimum and what the other panes are set to (their wanted
  sizes, as the left edge always did). In a window too short for that the minimum wins, so in a
  window narrower than 980 points with the right panel open the left panel can only be dragged
  to its minimum. The alternatives, not chosen: use the widths the other panes show now (the left
  panel could then take room the window has already taken from the right panel, but could not
  go back, because the right panel grows back as the left one shrinks), or use the other panes'
  minimums (a drag would squeeze them).
- When the row is too short, the right panel gives way first (as before), then the left panel,
  each down to its minimum. A strip (a collapsed panel) never gives way. For a chain of columns
  the author suggests that the one farthest from the flexible part gives way last.
- A saved size over the maximum is drawn at the maximum and stays in the file as it was until the
  user drags; a size that is the default is saved as nothing.
- A double-click is the second press and release of the system's own click count (two). It does
  nothing else: a single click on a divider changes nothing and saves nothing.
- The left panel keeps its numbers: default 240, minimum 180, maximum 480 points. The right
  panel's numbers are unchanged too (380, 280, 640), and the centre keeps at least 360 points.
- Proposals for the dividers still to be built, as starting points for their authors and not
  decisions: history list default 304 (its width today), minimum 220, maximum 560; blame gutter
  default 216 (its width today), minimum 140, maximum 400; graph labels default 184, minimum 40,
  maximum 420; graph lanes minimum 72, maximum 720, with no saved default (the graph chooses it
  from the history); graph date default 104, minimum 56, maximum 240. The graph keeps saving its
  column widths under `columns.*` (a saved size has one key, and a divider that exists in 0.5.0
  keeps its 0.5.0 key); the graph package wires that save to the shared divider.
- Not done here: the right panel's edge and its collapse, the left panel's collapse, the strips
  and their glyph, the shortcuts, the dividers of the history and the graph.
