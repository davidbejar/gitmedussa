# The commit graph

This page explains how to read the commit graph in the centre of the window and how to move around
in it: rows, lines, labels, selecting several commits, the rows for uncommitted changes and
stashes, and the two layouts. It ends with what to expect on a very large repository. To show only
some branches, see [Hide and solo branches](hide-and-solo.md).

## What the rows are

<figure markdown="span">
  ![Rows of the commit graph with coloured lanes, author initials in circles, branch labels, three stash rows with their snake heads, and each commit's message](../assets/screens/graph-lanes-crop.png)
  <figcaption>Each row is a commit: its labels at the left, its place in the lanes with the author's initials, and its message.</figcaption>
</figure>

Each row is one commit. The graph shows every commit that can be reached from a local branch, a
remote branch, a tag or the checked-out commit (`HEAD`), newest first by date. Each stash is a row
too. Other references, such as notes, are not shown.

A row shows, from left to right:

- the branch and tag **labels** that point at the commit;
- the **graph cell**: the coloured lines and the commit's circle;
- the first line of the **commit message**;
- in the wide layout, the **author**, the **date** ("3 days ago") and the first seven characters
  of the commit hash (**SHA**).

Each row also has a faint wash of its lane's colour behind it.

## Select a commit and move around

- **Click** a row to select it. The details panel opens with its details.
- **Down** (or **J**) selects the row below, **Up** (or **K**) the row above. **Home** selects the
  first row and **End** the last (so do **Cmd+Up** and **Cmd+Down** on macOS, and **Ctrl+Home**
  and **Ctrl+End** on Windows). **Page Up** and **Page Down** move a page: the rows in view, less
  one. With branches hidden, the keys move over the rows shown. These keys work when the graph has
  the keyboard: click a row to give it the keyboard. With nothing selected, a move key selects the
  first row. The first row is **Uncommitted changes** when there is one. See
  [Keyboard shortcuts](shortcuts.md#in-the-graph).
- **Escape** closes an open diff; pressed again, it clears the selection, and the details panel
  collapses to a narrow strip at the right edge of the window.
- **Click the selected row** to clear the selection. With a diff open, that click closes the diff
  first and keeps the row selected. A double-click on the selected row does this once: its second
  click is ignored. A double-click on any other row selects it.
- **Scroll** with the mouse wheel, the trackpad or the scroll bar at the right.
- **Jump** to a branch, tag or stash by clicking it in the branches panel, or with gitMedussa's
  finder, the box over the window that **Cmd+P** (macOS) or **Ctrl+P** (Windows) opens (see
  [Search and the finder](search-and-finder.md)). To find a commit by its message, author or
  hash, use [Search commits](search-and-finder.md#find-a-commit).

While a diff of a commit's file is open, selecting another commit keeps the diff open and shows the
same file in that commit, when that commit changed it; otherwise the diff closes. Selecting the
**Uncommitted changes** row, a stash or nothing closes the diff, and so does selecting anything
while a stash's file is shown.

A right-click on a commit's row opens a menu with **Hide** and **Solo** for the branches at that
commit, and **Show all**. A right-click on a branch label opens that branch's own menu. See [Hide
and solo branches](hide-and-solo.md#right-click-a-commit). The other actions a commit's menu could
hold, and dragging in the graph, are planned for a later version.

## Select several commits and compare them

<figure markdown="span">
  ![Two commits selected in the graph, both rows tinted, and the details panel on the right reading Comparing 2 commits with the two ends of the comparison and the list of changed files](../assets/screens/compare.png)
  <figcaption>Two commits selected: the details panel compares the older with the newer.</figcaption>
</figure>

To see what changed between two commits, select both:

- **Cmd-click** (macOS) or **Ctrl-click** (Windows) a row to add it to the selection, or to take it
  out again.
- **Shift-click** a row to select every commit from the selected commit down or up to it. With
  several selected, the range starts at the commit you last clicked without Shift, and a new
  Shift-click replaces the range.
  A range can be as long as you like, rows scrolled out of view included.

Every selected row is washed in the selection colour. With two commits or more selected, the
details panel compares them: it shows one diff from the **oldest** selected commit to the
**newest**, found by their place in the graph (the lower row is the older). The commits in between
do not matter, and neither do gaps or branches: only the two ends count, and the changes the oldest
commit itself made are not included. What the panel shows is in
[Compare two commits](commit-details-and-diff.md#compare-two-commits).

- Only commits and stashes can be selected together. The **Uncommitted changes** row cannot: a
  Cmd-click or Ctrl-click on it does nothing, and a Shift-click range towards it stops at the first
  commit.
- A Cmd-click or Ctrl-click with nothing selected, or a Shift-click with nothing selected, selects
  just that commit.
- Taking commits out until only one is left shows that commit as usual.

To go back to one commit:

- **Click** any row: only that row is selected.
- **Down** or **Up** (or **J** or **K**) select one commit: the row below or above the last one you
  clicked.
- **Escape** clears the whole selection. With a diff open, the first **Escape** closes the diff.

While several commits are selected, **Copy the commit hash** in the finder is greyed out, and the
details panel shows no branch or tag labels. A selection of several works the same in the
one-column graph beside a diff.

## Lines, lanes and colours

Each vertical line of the graph is a **lane**. A branch keeps its lane, and its colour, from its
newest commit down to where it began. Lanes use eight colours; a new line takes a colour that
differs from the lines next to it. A lane freed by a branch that ended is used again further down.

A commit's circle shows the author's initials on a coloured disc, ringed in the lane's colour.
The initials come from the author's name, or from the email address when there is no name, or
**?** when there is neither. No pictures are downloaded.

Rest the pointer on a circle for half a second to see who made the commit: a tooltip says
**Author:** and the name. When the commit message ends with `Co-authored-by:` lines, a second line says **Co-authors:** and their names, each once, up to eight, then **and 3
more** (for example). The names come from the trailers; their email addresses are not shown. A
message longer than 256 KB names none. The co-authors are read when you hover, for that one
commit, and not with the history, so they appear a moment after the author.

The tooltip goes away when you press a key, scroll, click, move the pointer off the circle or
switch tabs.

A **merge** commit is drawn as a small dot instead of a circle with initials. The line to the
merged branch leaves the dot sideways, with one bend, into that branch's lane. A merge commit and
a stash have no circle, so the dot and the stash's snake show no author tooltip.

Lines never move sideways between commits. As a result the graph can be wider than it needs to be;
packing lanes more tightly is an open question for a later version.

## Branch and tag labels

The first column (**Branch / tag** in the wide layout) holds one chip per name that points at the
commit:

- **The checked-out branch** comes first. Its chip is filled with the lane's colour, in bold.
- **Other local branches and remote branches** have a chip tinted with the lane's colour and
  outlined. A remote branch carries its remote's name in front, as in `origin/main`; otherwise the
  two look alike.
- **Tags** have a grey chip.
- **A detached `HEAD`** (a commit checked out without a branch) has a filled **HEAD** chip.
- When the chips do not fit, a **+N** chip says how many more there are. Widen the column to see
  them ([Panels and layout](panels-and-layout.md)), or find the name in the branches panel.

Rest the pointer on a **+N** chip to see every label of the commit in a tooltip, one chip each,
with the same tooltip delay of half a second.

A name that does not fit in its chip is cut in the middle, so that its start and its ending both
stay readable, for example `origin/…hide-solo`. The one-column graph's labels column cuts names the
same way.

The label of a hidden branch is not drawn ([Hide and solo branches](hide-and-solo.md)).

The remote's own pointer to its default branch (`origin/HEAD`) is not shown.

The toolbar and the status bar always name the branch you are on.

## The "Uncommitted changes" row and its snake head

<figure markdown="span">
  ![The Uncommitted changes row at the top of the graph, selected, with its WIP mark and the counts of staged, unstaged and untracked files (its snake head is outside the narrow graph column), and the three lists in the details panel](../assets/screens/uncommitted.png)
  <figcaption>Work you have not committed yet sits on top of the commit it is based on.</figcaption>
</figure>

When the working folder has changes that are not committed, the top row of the graph is
**Uncommitted changes**:

- a **WIP** badge, the label **Uncommitted changes**, and the counts that are not zero, for
  example **2 staged**, **3 unstaged**, **1 untracked**;
- during a merge, rebase, cherry-pick, revert or patch apply, a notice in front of the label:
  **Merge in progress**, **Rebase in progress**, **Cherry-pick in progress**,
  **Revert in progress** or **Patch apply in progress**;
- in the graph cell, a small snake-head marker (the head of a snake from the gitMedussa logo),
  filled in the colour of the checked-out commit's lane, with a banded tail that narrows as it runs
  down to that commit.

The author, date and hash cells stay empty. When the working folder is clean, there is no such
row. Select it to see the staged, unstaged and untracked files
([Commit details and diffs](commit-details-and-diff.md#see-your-uncommitted-changes)).

## Stash rows

<figure markdown="span">
  ![The newest stash, "On main", selected in the graph: its row with an outlined snake head and STASH badge, and its lane running down to the main branch, with the stash details on the right](../assets/screens/stash-row.png)
  <figcaption>A stash is a row of its own, joined to the commit it was made on.</figcaption>
</figure>

Each stash is its own row, joined to the commit it was made on. The row starts with a **STASH**
badge, then the stash's message. Its marker is a tiny snake: a short curved body leaves the
stash's line sideways and ends in a small snake head, drawn as an outline. In the full graph the
head leans away from the nearest line in use, to the left or to the right; in the one-column graph
beside a diff it always leans to the right. A click on the snake selects the stash's row. The extra
commits Git makes inside a stash are never drawn.

Select a stash row to see what it holds ([Commit details and diffs](commit-details-and-diff.md#see-what-a-stash-holds)).

## The two layouts

The graph has two layouts and chooses one from the room the centre of the window has.

| Layout | Columns |
|---|---|
| **Wide** | A header row, then **Branch / tag**, **Graph**, **Commit message**, **Author** (with the initials), **Date** and **SHA** |
| **Compact** | No header. The labels, the graph, the message and one column with the date |

In the default window, with the side panels at their default widths, the graph is wide. With
wider side panels or a narrower window it becomes compact; to get the wide layout back, make the
window wider or drag the side panels narrower. Collapsing a panel gives the message more room but
does not switch the layout, so rows do not jump under the pointer. The exact rule is in
[Reference: how the layout is chosen](#reference-how-the-layout-is-chosen).

In both layouts a thin line marks each edge between two columns, also in the compact layout,
which has no header. Under the pointer the line turns green and can be dragged
([Panels and layout](panels-and-layout.md)).

The **Graph** column grows by itself with the history, up to eleven lanes (360 points). Lanes
further to the right are drawn in their place but cut off at the column's edge: drag the edge to
the right to see them.

### The one-column graph beside a diff

<figure markdown="span">
  ![A split diff open beside the one-column graph, whose edge has been dragged out so that the labels column shows the branch chips, some cut in the middle, to the left of the lanes; at the top of the lanes the head of the Uncommitted changes lane and, beside its dashed tail, the three stash heads](../assets/screens/one-column-labels.png)
  <figcaption>The one-column graph beside a diff, with its edge dragged out to show the labels column.</figcaption>
</figure>

While a diff is open, the graph shrinks to a **one-column graph** beside it: the lanes only, 44
points wide, so the diff gets the room. Its right edge can be dragged:

- **Drag the edge to the right** to open a labels column on the left of the lanes, with the same
  branch and tag chips as the full graph (and a **+N** chip for what does not fit). The graph can
  be up to 344 points wide. The diff always keeps at least 316 points; in a narrow window the graph
  is drawn narrower, and your width comes back when there is room.
- **Double-click the edge** to close the labels column again.
- The width is remembered across restarts. It is one setting for the whole window, so it stays
  when you close the diff and open another, in every tab.

In the one-column graph the commit's circle is the avatar. Resting the pointer on it, or on the
**+N** chip of the labels column when it is open, shows one tooltip with the author and the
co-authors, then the commit's labels.

## On a very large history

<figure markdown="span">
  ![Animation of the commit graph scrolling through a long history](../assets/screens/scroll.webp)
  <figcaption>A scripted scroll through the 588-commit demo repository, captured one frame at a time and played back at 15 frames per second. It shows the layout while scrolling, not the application's speed.</figcaption>
</figure>

gitMedussa is designed and measured for repositories of about 100,000 commits and a few hundred
branches.

- **Rows appear before the history has finished loading.** The first 64 commits are drawn as soon
  as they are read, then the rest arrive in large batches; the status bar counts them
  (**… commits loaded…**) until the end.
- **Only the rows on screen are drawn**, so the drawing work while you scroll does not grow with
  the length of the history.
- **Search works while loading**: matches are added as rows arrive.

On an Apple M1 Pro with a synthetic test repository of 100,000 commits, the first rows were on
screen a median of 217 ms after launch, over 10 warm launches (the project's benchmark run of
2026-12-13). No figures exist for Windows. The method and the memory figures are in
[Performance](../performance/overview.md).

A repository without a commit-graph file loads more slowly. With 10,000 commits or more,
gitMedussa shows a hint with the command that creates the file ([A tour of the window](tour.md#a-hint-for-very-large-histories)).

## Reference: how the layout is chosen

The graph is wide when the centre is at least 734 points wide (points are the system's unit for
window sizes; on a Mac's high-resolution screen one point is two pixels). The centre counted here
is the window's width minus the set widths of the branches panel and the details panel, counted as
if both were open. That is why collapsing a panel never switches the layout.

In the default window of 1,280 points, with the panels at their default widths of 210 and 330
points, the centre is 740 points, so the graph is wide. A branches panel of 300 points and a
details panel of 400 points leave 580 points, which is compact. The widths of every
panel and column are in [Panels and layout](panels-and-layout.md#reference-sizes).
