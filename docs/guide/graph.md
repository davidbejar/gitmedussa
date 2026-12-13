# The commit graph

This page explains how to read the commit graph in the centre of the window and how to move around
in it: rows, lines, labels, the rows for uncommitted changes and stashes, and the two layouts. It
ends with what to expect on a very large repository.

## What the rows are

<!-- picture: graph-lanes | a close-up of about a dozen rows of the graph in the wide layout: several crossing lanes in different colours, a merge dot, author circles with initials, the checked-out branch chip, a remote branch chip, a tag chip and a +N chip | alt: Rows of the commit graph with coloured lanes, author initials, branch and tag labels and a merge commit | caption: Each row is a commit: its labels, its place in the lanes, its message, author, date and hash. -->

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
- **Up** and **Down** select the row above or below.
- **Escape** closes an open diff; pressed again, it clears the selection, and the details panel
  collapses to a narrow strip at the right edge of the window.
- **Click the selected row** to clear the selection. With a diff open, that click closes the diff
  first and keeps the row selected.
- **Scroll** with the mouse wheel, the trackpad or the scroll bar at the right. There are no
  Page Up, Page Down, Home or End keys in the graph.
- **Jump** to a branch, tag or stash by clicking it in the branches panel, or with gitMedussa's
  finder, the box over the window that **Cmd+P** (macOS) or **Ctrl+P** (Windows) opens (see
  [Search and the finder](search-and-finder.md)). To find a commit by its message, author or
  hash, use [Search commits](search-and-finder.md#find-a-commit).

While a diff of a commit's file is open, selecting another commit keeps the diff open and shows the
same file in that commit, when that commit changed it; otherwise the diff closes. Selecting the
**Uncommitted changes** row, a stash or nothing closes the diff, and so does selecting anything
while a stash's file is shown.

There is no right-click menu on commits or branches, and nothing can be dragged in the graph:
those actions are planned for a later version.

## Lines, lanes and colours

Each vertical line of the graph is a **lane**. A branch keeps its lane, and its colour, from its
newest commit down to where it began. Lanes use eight colours; a new line takes a colour that
differs from the lines next to it. A lane freed by a branch that ended is used again further down.

A commit's circle shows the author's initials on a coloured disc, ringed in the lane's colour.
The initials come from the author's name, or from the email address when there is no name, or
**?** when there is neither. No pictures are downloaded.

A **merge** commit is drawn as a small dot instead of a circle with initials. The line to the
merged branch leaves the dot sideways, with one bend, into that branch's lane.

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

The remote's own pointer to its default branch (`origin/HEAD`) is not shown.

The toolbar and the status bar always name the branch you are on.

## The "Uncommitted changes" row and its snake head

<!-- picture: uncommitted | the top of the graph with the Uncommitted changes row selected: the WIP badge, the counts, the filled snake head and its banded tail running down to the checked-out commit; the details panel shows the Staged, Unstaged and Untracked lists | alt: The Uncommitted changes row at the top of the graph, marked with a snake head, and its three lists in the details panel | caption: Work you have not committed yet sits on top of the commit it is based on. -->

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

<!-- picture: stash-row | a stash row next to the commit it was made on: the outlined snake head on the lane, the STASH badge and the stash message, with the Uncommitted changes row visible above if possible | alt: A stash row in the graph with its outlined snake head and STASH badge | caption: A stash is a row of its own, joined to the commit it was made on. -->

Each stash is its own row, joined to the commit it was made on. The row starts with a **STASH**
badge, then the stash's message. Its marker is a smaller snake head, drawn as an outline. The extra
commits Git makes inside a stash are never drawn.

Select a stash row to see what it holds ([Commit details and diffs](commit-details-and-diff.md#see-what-a-stash-holds)).

## The two layouts

The graph has two layouts and chooses one from the room the centre of the window has.

| Layout | Columns |
|---|---|
| **Wide** | A header row, then **Branch / tag**, **Graph**, **Commit message**, **Author** (with the initials), **Date** and **SHA** |
| **Compact** | No header. The labels, the graph, the message and one column with the date |

In the default window, with the side panels at their default widths, the graph is compact. To get
the wide layout, make the window wider or drag the side panels narrower. Collapsing a panel gives
the message more room but does not switch the layout, so rows do not jump under the pointer. The
exact rule is in [Reference: how the layout is chosen](#reference-how-the-layout-is-chosen).

The compact layout has no header, so its column edges are invisible until the pointer is over one:
a thin green line then shows where to drag ([Panels and layout](panels-and-layout.md)).

While a diff is open, the graph shrinks to a **one-column graph** beside it: the lanes only, so the
diff gets the room. There, a stash keeps a small dashed square as its marker.

## On a very large history

<!-- picture: scroll | animation: a scripted scroll down through a long stretch of the demo repository's history in the main window, then back up | alt: Animation of the commit graph scrolling through a long history | caption: A scripted scroll through the demo repository, captured one frame at a time and played back at 15 frames per second. It shows the layout while scrolling, not the application's speed. -->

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

In the default window of 1,280 points, with the panels at their default widths of 240 and 380
points, the centre is 660 points, so the graph is compact. A branches panel of 180 points and a
details panel of 280 points leave 820 points, enough for the wide layout. The widths of every
panel and column are in [Panels and layout](panels-and-layout.md#reference-sizes).
