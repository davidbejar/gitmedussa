# Panels and layout

This page shows how to hide the side panels, resize the parts of the window, and what happens in a
narrow window. The exact sizes are in a reference section at the end.

## Hide or collapse a side panel

<!-- picture: replace panels-collapsed.png: both panels collapsed on the demo repository, with the 1-point divider lines between the graph's columns -->
<figure markdown="span">
  ![The window with the branches panel and the details panel collapsed into narrow strips](../assets/screens/panels-collapsed.png)
  <figcaption>Both side panels collapsed: the graph gets the width.</figcaption>
</figure>

Each side panel can collapse into a narrow strip that shows its name written downwards,
**Branches** on the left and **Details** on the right, under a small window-with-side-bar button.
Click anywhere on a strip to open its panel again.

| To collapse or open | Branches panel (left) | Details panel (right) |
|---|---|---|
| Keyboard, macOS | **Cmd+B** | **Cmd+Option+B** |
| Keyboard, Windows | **Ctrl+B** | **Ctrl+Alt+B** (outside text boxes, see [Keyboard shortcuts](shortcuts.md)) |
| Button | The side-bar button at the right of the **Filter** row | The side-bar button at the right of the panel's header |
| Menu (macOS) | **View > Toggle Branches Panel** | **View > Toggle Details Panel** |
| Command in gitMedussa's finder (the box over the window that **Cmd+P** or **Ctrl+P** opens) | **Hide branches panel** / **Show branches panel** | **Hide details panel** / **Show details panel** |

The buttons' tooltips name the key, for example **Hide branches (⌘B)** on macOS or
**Hide details (Ctrl+Alt+B)** on Windows.

Collapsing a panel gives its room to the commit message column. It does not switch the graph between
its wide and compact layouts ([The commit graph](graph.md#the-two-layouts)).

## When the details panel opens and closes by itself

The details panel follows the selection:

- It **opens** when you select a commit, a stash or the **Uncommitted changes** row.
- It **collapses** into its strip when nothing is selected. gitMedussa starts with nothing selected,
  so the panel starts collapsed.
- **Collapsing or opening it by hand** holds only until the selection changes; then the rule above
  applies again.
- Clear the selection with **Escape** or by clicking the selected row. With a diff open, the first
  **Escape** or click closes the diff, and a second one clears the selection.

The branches panel never collapses by itself: it stays as you left it.

## Resize a part of the window

<!-- picture: replace panels.webp: the same animation with the 1-point lines visible at rest and the 210 and 330 point default panels -->
<figure markdown="span">
  ![Animation of a panel edge being dragged, and both side panels collapsing into their strips](../assets/screens/panels.webp)
  <figcaption>Drag an edge to resize; collapse a panel to give the graph the room.</figcaption>
</figure>

You can drag the edges of both side panels, of the file history's list and blame gutter, the
edges between the graph's columns, and the right edge of the one-column graph beside a diff. At
rest each edge shows a thin line, one point wide, in the colour of the window's borders. Move the
pointer over one and the line turns green, and the pointer becomes the resize arrow; while you
drag, the line is solid green.

- **Drag** an edge to resize. The size is saved when you let go.
- **Double-click** an edge to put it back to its default size. On an edge between two of the
  graph's columns, only the column on the left of the edge is put back (see
  [The graph's columns](#the-graphs-columns)).

The compact layout of the graph has no header row, but its column edges show the same thin lines
over the rows.

Each part has a smallest and a largest size; they are listed in
[Reference: sizes](#reference-sizes).

## Narrow windows

When the window is too narrow for your sizes, the details panel shrinks first, down to its
smallest width, and then the branches panel. A collapsed panel's strip never shrinks. Your saved
sizes are not changed: widen the window again and the panels come back to them.

In a narrow window the graph uses its compact layout, and whenever it does, the search count takes
its short form (**3/12**). The buttons in the diff's header move to a second line rather than cover
the path.

## What is remembered

The sizes, and whether the branches panel is collapsed, are remembered across restarts. They are
one set for the whole application, shared by every tab. Whether the details panel is open is not
remembered: it follows the selection. The full list is in
[Settings: what gitMedussa remembers](settings.md#what-gitmedussa-remembers).

## Reference: sizes

Sizes are in points, the unit the system uses to measure windows (on a Mac's high-resolution
screen, one point is two pixels). The window opens at 1,280 by 800 points, centred, and can be
made no smaller than 1,000 by 600.

### Panels

| Edge | Default | Smallest | Largest | Notes |
|---|---|---|---|---|
| Branches panel (left) | 210 | 180 | 480 | |
| Details panel (right) | 330 | 280 | 640 | The centre keeps at least 360 |
| File history: the list of commits | 304 | 220 | 560 | The Diff or File view keeps at least 320 |
| File history: the blame gutter | 248 | 140 | 400 | The code keeps at least 160. Below about 207 the "ago" is hidden. Shown only with blame on |
| A collapsed panel's strip | 28 | 28 | 28 | |

### The graph's columns

| Column | Default | Smallest | Largest |
|---|---|---|---|
| **Branch / tag** (labels) | 184 | 40 | 420 |
| **Graph** (lanes) | chosen from the history: 30 for each lane plus 12, at least 72 and at most 360 (eleven lanes); the lane of the uncommitted changes' snake counts | 72 | 720, or the width that shows every lane when that is more |
| **Commit message** | takes what is left | 160 | |
| **Author** (wide layout) | 132 | 72 | 400 |
| **Date** (wide layout) | 104 | 56 | 240 |
| **SHA** (wide layout) | 68 | 58 | 160 |
| Date (compact layout) | 108 | 56 | 240 |

The wide layout has five column edges: between the labels and the graph, the graph and the
message, the message and the author, the author and the date, and the date and the SHA. The compact
layout has three: labels and graph, graph and message, message and date. The two layouts keep their
own widths.

A double-click on a column edge resets the column to the left of that edge:

| Double-click the edge after | It resets |
|---|---|
| the labels | the labels |
| the lanes | the lanes |
| the message | nothing (the message column has no width of its own) |
| the author | the author |
| the date | the date |

The SHA column has no edge on its right, so it cannot be reset from an edge. In the compact layout
the same holds for the date column: the edge on its left belongs to the message, and resets
nothing.

A reset lanes column goes back to being sized from the history. Lanes beyond the column's width
are cut off at its edge; drag the edge to the right to see them.

When the centre is too narrow for the widths you chose, the columns give way so that the message
keeps at least 160 points. In the wide layout the lanes give way first, then the labels, then the
author, the date and the SHA, none below its smallest size. In the compact layout the labels give
way first, down to 40 points, then the lanes, down to 36 points (one lane).

### The one-column graph beside a diff

| Edge | Default | Smallest | Largest | Notes |
|---|---|---|---|---|
| The one-column graph's right edge | 44 (the lanes only) | 44 | 344 (the lanes and a labels column of 300) | The diff keeps at least 316. A double-click puts back 44 |

The width is remembered across restarts, once for the whole window.

How the graph chooses between its wide and compact layouts from these widths is in
[The commit graph](graph.md#reference-how-the-layout-is-chosen).
