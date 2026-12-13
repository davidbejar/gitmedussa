# Fix round 0.5.1 (package 6): the graph's column edges, as built

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the graph's column edges (fix round 0.5.1, package 6). Records this note serves: [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](../../decisions/design/0119-draggable-dividers.md), [DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](../../decisions/design/0120-divider-limits.md), [DES-0131: Open: should a double-click on a graph column edge reset both columns it moves, or only the one on the left?](../../decisions/design/0131-open-edge-double-click-resets-both.md), [DES-0132: Open: should the compact graph layout get a header or a visible resting mark for its edges?](../../decisions/design/0132-open-compact-layout-header.md), [DES-0092: Settings are written 0.4 s after a change, off the main thread, and an unreadable file is kept, not replaced](../../decisions/design/0092-saving-restoring-working-choices.md).

What the maintainer asked (2026-12-12): draggable edges in the graph, after the branch labels,
after the lanes and at the date column, found in a window that did not seem to have them. They
exist since 0.5.0 (five edges in the wide layout, three in the compact one), but the strips were
invisible and the hover shade was very faint, and the default window is the compact layout, which
has no header. The decisions of the round that apply (dividers findable, a double-click puts a
divider back, limits, one saved set) are the maintainer's. Everything below is the author's working
choice unless it says otherwise.

**The edges.** Wide layout: labels|graph, graph|message, message|author, author|date, date|sha.
Compact layout: labels|graph, graph|message, message|date (the single date column, saved as
`columns.meta`). The one-column graph beside an open diff has no columns and is unchanged.

## Built.

- Findable. Under the pointer an edge shows a line 2 points wide in the middle of its 6 point
  strip, over the full height of the graph view, in the accent colour at 60 % opacity; while it is
  dragged the line is the accent colour at full opacity. At rest nothing is drawn. The old faint
  shade is gone. The colours, the 2 point line and the 6 point strip are the shared divider's
  (`hover_line()`, `held_line()`, `LINE_WIDTH`, `HANDLE_WIDTH` of `shell/divider/handle.rs`, used by
  `graph/view/edges.rs`), so there is one source for the look.
- Cost per frame. The graph is the hot path, so the edges add almost nothing to a frame: a strip
  is a bare element (cursor, mouse block, drag start), and one canvas laid over the view, for all
  the strips, puts a hitbox on each strip, paints the line of the edge under the pointer, and
  registers three window listeners for the whole view (a mouse move that asks for a frame when the
  pointer enters or leaves an edge, the press, which notes which strip it was on, and the release,
  which ends a drag and handles the double-click). Counted with a counting allocator for one redraw of the full window
  (`tests/graph_alloc.rs`): before the edges had a line, 2641 allocations wide and 1965 compact;
  with a child element and three listeners on each strip, 2697 and 1999; now 2643 and 1968, and the
  test holds both to 5 over the first figures. After the side panels were merged the same redraw
  without the edges' line is 2713 and 2036 (the panels' strips and controls), with the edges 2715 and 2039;
  the bounds follow the new base. Only the held edge and the edge last painted as hovered are fields of the view.
- Double-click. A double-click (a click count of two) on an edge puts back the columns that edge
  moves: labels|graph resets the labels (184) and the lanes; graph|message the lanes;
  message|author the author column (132); message|date in the compact layout the date column
  (108); author|date both (132, 104); date|sha both (104, 68). The lanes column goes back to
  being chosen from the history, not to a width. A single click, or two single clicks, change
  nothing, and a second press that goes on to drag is a drag, not a reset, and a double-click resets only when its press and its release are on the same strip. Reading, not a decision: "that column" was read as "the columns the edge moves", so
  that the SHA column can be put back too. The alternative is the column to the left of the edge
  only.
- Saved. The drag changes the widths as the pointer moves and asks for no save. The release (over
  the strip or anywhere) sends one `ColumnsSettled`, and a reset sends one; the window saves on it
  through its usual path (a pause, then one write off the main thread; the quit writes the last
  state at once). A width equal to its default is saved as nothing (the lanes have no fixed
  default and are kept as dragged). A drag that changes nothing saves nothing.
- Kept from 0.5.0: the limits of every column and the message column's 160 point minimum; the
  wide and compact layouts keep their own widths (`columns.date` and `columns.meta` apart); a click
  on a strip selects no row; the wheel over a strip scrolls the graph; a drag goes on outside the
  strip and the window and ends on release anywhere.
- Storage. The graph keeps its own column code and its `columns.*` keys, not the shared `Sizes`
  and no `layout.*` key.

Two things follow in the record of the saving: the graph's column widths now have a change event
(the one above), so the sentence in the iteration 4 saving row that the column widths "have no
change event" no longer holds for them (it still holds for the folds). A drag that ends where it
began saves nothing, also on the lanes edges: the lanes column stays automatic then. In a centre
too short for the columns, a drag fixes the neighbours that are squeezed at the width they have
(code of 0.5.0); that now reaches the file at the release. Reported, not changed.

**Not changed, and open for the maintainer.** The compact layout, which is the default window, has
no header, so the edges there are findable only by the hover line. Whether the compact layout
should get a header or a visible resting mark is a design decision that is not made.

**Not observable on the test platform** (the standing exception): how the line looks on a screen.
Which quads are painted, their size, place and colour, and the held and hover states are tested.
To look at, on the Mac at 2x and on Windows at 100 %: the line is crisp and centred on the edge,
it follows the edge while dragging, and it is visible against the rows.
