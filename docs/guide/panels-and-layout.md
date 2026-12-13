# Panels and layout

How to resize the parts of the window, collapse the side panels, and what gitMedussa remembers of
your layout. Sizes are in points, the unit the system uses to measure windows (on a Mac's
high-resolution screen, one point is two pixels).

<!-- picture: panels | animation: drag the edge of the branches panel, double-click it to put it back, collapse the branches panel with Cmd+B, then collapse and open the details panel | alt: Animation of a panel edge being dragged and reset, and both side panels collapsing into their strips | caption: Drag an edge to resize, double-click to reset, collapse a panel to give the graph the room. -->

## Resize a part of the window

Every edge listed below can be dragged. Edges are invisible at rest. Move the pointer over one and
a thin line in the accent colour appears, and the pointer becomes the resize arrow; while you drag,
the line is solid. **Double-click** an edge to put it back to its default size. A size is saved
when you let go.

| Edge | Default | Smallest | Largest | Notes |
|---|---|---|---|---|
| Branches panel (left) | 240 | 180 | 480 | |
| Details panel (right) | 380 | 280 | 640 | The centre keeps at least 360 |
| File history: the list of commits | 304 | 220 | 560 | The Diff or File view keeps at least 320 |
| File history: the blame gutter | 216 | 140 | 400 | The code keeps at least 160. Below about 207 the "ago" is hidden. Shown only with blame on |

### The graph's columns

The graph's column edges work the same way. Each column has its own limits:

| Column | Default | Smallest | Largest |
|---|---|---|---|
| **Branch / tag** (labels) | 184 | 40 | 420 |
| **Graph** (lanes) | chosen from the history, up to 240 (360 to show the uncommitted changes' lane) | 72 | 720 |
| **Commit message** | takes what is left | 160 | |
| **Author** (wide layout) | 132 | 72 | 400 |
| **Date** (wide layout) | 104 | 56 | 240 |
| **SHA** (wide layout) | 68 | 58 | 160 |
| Date (compact layout) | 108 | 56 | 240 |

The wide layout has five edges: between the labels and the graph, the graph and the message, the
message and the author, the author and the date, and the date and the SHA. The compact layout has
three: labels and graph, graph and message, message and date. The two layouts keep their own
widths.

A double-click on a column edge resets the columns that edge moves. The edge after the labels
resets the labels and the lanes; after the lanes, the lanes; after the message, the author (or the
date in the compact layout); after the author, the author and the date; after the date, the date
and the SHA. A reset lanes column goes back to being sized from the history.

!!! note
    The compact layout, which the default window uses, has no header row, so its column edges can
    only be found by moving the pointer across the rows until the line appears.

## Collapse a side panel

<!-- picture: panels-collapsed | both side panels collapsed into their strips, Branches on the left and Details on the right, with a commit selected and the graph using the full width | alt: The window with the branches panel and the details panel collapsed into narrow strips | caption: Both side panels collapsed: the graph gets the width. -->

Each side panel can collapse into a strip 28 points wide that shows its name written downwards,
**Branches** on the left and **Details** on the right, under a small window-with-side-bar button.
Click anywhere on a strip to open its panel again.

| To collapse or open | Branches panel (left) | Details panel (right) |
|---|---|---|
| Keyboard, macOS | **Cmd+B** | **Cmd+Option+B** |
| Keyboard, Windows | **Ctrl+B** | **Ctrl+Alt+B** (outside text boxes, see [Keyboard shortcuts](shortcuts.md)) |
| Button | The side-bar button at the right of the **Filter** row | The side-bar button at the right of the panel's header |
| Menu (macOS) | **View > Toggle Branches Panel** | **View > Toggle Details Panel** |
| Finder command | **Hide branches panel** / **Show branches panel** | **Hide details panel** / **Show details panel** |

The buttons' tooltips name the key, for example **Hide branches (⌘B)** on macOS or
**Hide details (Ctrl+Alt+B)** on Windows.

Collapsing a panel gives its room to the commit message column. It does not switch the graph between
its wide and compact layouts ([The commit graph](graph.md#the-two-layouts-and-their-columns)).

## When the details panel opens and closes by itself

The details panel follows the selection:

- It **opens** when you select a commit, a stash or the **Uncommitted changes** row.
- It **collapses** into its strip when nothing is selected. gitMedussa starts with nothing selected,
  so the panel starts collapsed.
- **Collapsing or opening it by hand** holds only until the selection changes; then the rule above
  applies again.
- Clear the selection with **Escape** (twice if a diff is open) or by clicking the selected row.

The branches panel never collapses by itself: it stays as you left it.

## What is remembered

| Remembered across restarts | Not remembered |
|---|---|
| The widths of both side panels | Whether the details panel is open: it follows the selection |
| The width of the file history's list and of the blame gutter | The blame switches **Detect moved lines** and **Detect copied lines** |
| The widths of the graph's columns, for each layout | |
| Whether the branches panel is collapsed | |
| Which sections and folders of the branches panel are folded, for each repository | |

The sizes are one set for the whole application, shared by every tab. They are written to the
settings file shortly after a change and when you quit ([Settings](settings.md)).

## Narrow windows

The window can be made no smaller than 1000 by 600 points. When it is too narrow for the sizes you
set, the details panel gives way first, down to its smallest width, then the branches panel. A
collapsed panel's strip never gives way. Your saved sizes are not changed: widen the window again and the
panels come back to them.

In a narrow window the graph uses its compact layout, and whenever it does, the search count takes
its short form (**3/12**). The buttons in the diff's header move to a second line rather than cover
the path.
