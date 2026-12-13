# The commit graph

How to read the commit graph in the centre of the window: its rows, its coloured lines, its labels,
the rows for uncommitted changes and stashes, and its two layouts. Also how to select and move,
and what to expect on a very large repository.

<!-- picture: scroll | animation: a fast scroll through a long history, then a jump with the scroll bar, rows drawn at once | alt: Animation of the commit graph scrolling quickly through a long history | caption: The graph scrolls through the whole history without waiting. -->

## What the rows are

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

## Lines, lanes and colours

Each vertical line of the graph is a **lane**. A branch keeps its lane, and its colour, from its
newest commit down to where it began. Lanes use eight colours; a new line takes a colour that
differs from the lines next to it. A lane freed by a branch that ended is used again further down.

A commit's circle shows the author's initials on a coloured disc, ringed in the lane's colour.
The initials come from the author's name, or from the email address when there is no name, or
**?** when there is neither. No pictures are downloaded.

A **merge** commit is drawn as a small dot instead of a circle with initials. The line to the
merged branch leaves the dot sideways, with one bend, into that branch's lane.

Lines never wander sideways between commits. The price is that the graph can be wider than it
needs to be in places: packing lanes more tightly is an open question for a later version.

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
- in the graph cell, the **snake head** from the gitMedussa logo, filled in the colour of the
  checked-out commit's lane, with a banded tail that narrows as it runs down to that commit.

The author, date and hash cells stay empty. When the working folder is clean, there is no such
row. Select it to see the staged, unstaged and untracked files
([Commit details and diffs](commit-details-and-diff.md#see-your-uncommitted-changes)).

## Stash rows

<!-- picture: stash-row | a stash row next to the commit it was made on: the outlined snake head on the lane, the STASH badge and the stash message, with the Uncommitted changes row visible above if possible | alt: A stash row in the graph with its outlined snake head and STASH badge | caption: A stash is a row of its own, joined to the commit it was made on. -->

Each stash is its own row, joined to the commit it was made on. The row starts with a **STASH**
badge, then the stash's message (Git's default is "WIP on" and the branch). Its marker is a
smaller version of the snake head, drawn as an outline. The extra commits Git makes inside a stash
are never drawn.

Select a stash row to see what it holds ([Commit details and diffs](commit-details-and-diff.md#see-what-a-stash-holds)).

## The two layouts and their columns

The graph has two layouts and chooses one from the room the centre has.

| Layout | When | Columns |
|---|---|---|
| **Wide** | The centre is at least 734 points wide | A header row, then **Branch / tag**, **Graph**, **Commit message**, **Author** (with the initials), **Date** and **SHA** |
| **Compact** | The centre is narrower | No header. The labels, the graph, the message and one column with the date |

The width that decides is the window's width less the branches panel and the details panel at
their set widths, counted as if both were open. Collapsing a panel gives the message more room but
never switches the layout, so rows do not jump under the pointer.

In the default 1280-point window with the panels at their default widths, the centre is 660 points,
so the graph is compact. To get the wide layout, make the window wider, or drag the panels
narrower: for example a branches panel of 180 points and a details panel of 280 points leave 820
points. See [Panels and layout](panels-and-layout.md) for how to drag the column edges.

!!! note "Finding the column edges in the compact layout"
    The compact layout has no header, so its column edges are invisible until the pointer is over
    one: a thin line in the accent colour then shows where to drag.

While a diff is open, the graph shrinks to a **one-column graph** beside it: the lanes only, so the
diff gets the room. There, a stash keeps a small dashed square as its marker.

## Select a commit and move around

- **Click** a row to select it. The details panel opens with its details.
- **Up** and **Down** select the row above or below.
- **Escape** closes an open diff; pressed again, it clears the selection, and the details panel
  collapses to its strip.
- **Click the selected row** to clear the selection.
- **Scroll** with the mouse wheel, the trackpad or the scroll bar at the right. There are no Page
  Up, Page Down, Home or End keys in the graph.
- **Jump** to a branch, tag or stash by clicking it in the branches panel, or with the finder
  (**Cmd+P**, **Ctrl+P**). To find a commit by its message, author or hash, use
  [Search commits](search-and-finder.md).

There is no right-click menu on commits or branches, and nothing can be dragged in the graph:
those actions are planned for a later version.

## On a very large history

gitMedussa is designed and measured for repositories of about 100,000 commits and a few hundred
branches.

- **Rows appear before the history has finished loading.** The first 64 commits are drawn at
  once, then the rest arrive in large batches; the status bar counts them (**… commits loaded…**)
  until the end.
- **Scrolling stays smooth**, because only the rows on screen are drawn.
- **Search works while loading**: matches are added as rows arrive.

On the maintainer's Apple M1 Pro, with a 100,000-commit test repository, the first rows were on
screen a median 217 ms after launch (warm start, one official run of the project's benchmark). No
figures exist for Windows. The method, the memory figures and the rest are in
[Performance](../performance/overview.md).

A repository without a commit-graph file loads more slowly. With 10,000 commits or more,
gitMedussa shows a hint with the command that creates the file ([A tour of the window](tour.md#a-hint-for-very-large-histories)).
