# Hide and solo branches

This page shows how to take branches out of the commit graph so that only the ones that matter to
you are left, and how to bring them all back. Hiding only changes what the graph shows: it never
changes the repository.

## Hide a branch

<figure markdown="span">
  ![The branches panel with two branches hidden, shown dimmed with a closed eye, the 2 branches hidden line with its Show all link under the filter box, and the same note in the status bar](../assets/screens/hide-and-solo.png)
  <figcaption>Two branches hidden: dimmed rows, the Show all link under the filter box, and a note in the status bar.</figcaption>
</figure>

Any of these hides a local or remote branch:

- **The eye in the branches panel.** Move the pointer over a branch row: an eye appears at its
  right end. Click it. The eye on a remote's own row (such as `origin`) hides every branch of that
  remote at once.
- **The right-click menu of a branch.** Right-click a branch row in the branches panel, or a branch
  label in the graph (the full graph, or the labels column of the one-column graph beside a diff),
  and choose **Hide**.
- **The right-click menu of a commit.** Right-click a commit's row in the graph and choose **Hide**
  for one of the branches at that commit. [Right-click a commit](#right-click-a-commit) says how it
  looks.
- **The details panel.** When the selected commit has branch labels, the panel lists them as chips
  under the message. Each branch chip has two small icons: the eye hides the branch, the
  viewfinder solos it. Their tooltips say **Hide from the graph** and **Show only this branch**; on a
  hidden branch the eye's tooltip says **Show in the graph**.
  When the selected commit has no branch (no label at all, or only tags), a dimmed eye and a dimmed
  viewfinder stand after the chips; their tooltip says **This commit has no branch**, and clicking
  them does nothing.

<!-- PENDING PICTURE: take `details-no-branch` with tools/screenshots/capture.py, then remove this comment mark so that the figure shows (a missing file would break the site's strict build).
<figure markdown="span">
  ![The details panel of a commit that no branch points at: under the message, a dimmed eye and a dimmed viewfinder stand where the label chips would be](../assets/screens/details-no-branch.png)
  <figcaption>A commit with no branch: the eye and the viewfinder are dimmed, and clicking them does nothing.</figcaption>
</figure>
-->

## Solo a branch

**Solo** shows one branch and hides every other local and remote branch. Choose **Solo** in the
right-click menu of a branch, or click the viewfinder on its chip in the details panel.

Solo is a shortcut for hiding the others; it keeps no state of its own. A branch made after you
soloed, by a fetch or in your terminal, is shown.

## Right-click a commit

You do not have to find the branch's own row or chip first. Right-click a commit's row in the graph
(the full graph, or the one-column graph beside a diff) and a menu opens with **Hide** and **Solo**
for the branches that point at that commit. Local branches and remote branches are both listed;
tags, `HEAD` and stashes are not. The right-click does not change what is selected.

<!-- PENDING PICTURE: take `row-menu` with tools/screenshots/capture.py, then remove this comment mark so that the figure shows (a missing file would break the site's strict build).
<figure markdown="span">
  ![The menu of a commit with two branches: Hide and Solo for the first branch, a line, Hide and Solo for the second, a line, and Show all](../assets/screens/row-menu.png)
  <figcaption>A commit with two branches: Hide and Solo for each, then Show all.</figcaption>
</figure>
-->

The menu has one of three shapes:

- **One to four branches.** A flat list: **Hide** and **Solo** for each branch, with the branch's
  name in the line, such as **Hide origin/release/2.5**. A line separates one branch from the next. If
  a branch is already hidden, its first line says **Show** instead of **Hide**.
- **Five branches or more.** One line for each branch. A line opens a small menu beside it with
  **Hide** and **Solo** for that branch.
- **No branch.** The menu still opens, so that you can see why there is nothing to hide. **Hide** and
  **Solo** are greyed out and a line says **This commit has no branch**.

<!-- PENDING PICTURE: take `row-menu-submenu` with tools/screenshots/capture.py, then remove this comment mark so that the figure shows (a missing file would break the site's strict build).
<figure markdown="span">
  ![The menu of a commit with five branches: one line for each branch, and beside the second line a small menu with Hide and Solo](../assets/screens/row-menu-submenu.png)
  <figcaption>A commit with five branches: one line for each, and its small menu beside it.</figcaption>
</figure>
-->

<!-- PENDING PICTURE: take `row-menu-no-branch` with tools/screenshots/capture.py, then remove this comment mark so that the figure shows (a missing file would break the site's strict build).
<figure markdown="span">
  ![The menu of a commit with no branch: Hide and Solo greyed out, the line This commit has no branch, and Show all](../assets/screens/row-menu-no-branch.png)
  <figcaption>A commit with no branch: nothing to hide, and the menu says so.</figcaption>
</figure>
-->

In every shape the last line is **Show all**, set apart from the rest. It works only while a branch
is hidden, and is greyed out otherwise. A branch name longer than 40 characters is cut in the middle
in the menu, so that the menu stays narrow.

To open the small menu of a line, rest the pointer on the line for a moment, click it, or press
**Right** or **Enter**. **Left** or **Escape** closes the small menu; **Escape** pressed again closes
the whole menu. The other keys are the same as in every menu ([Keyboard
shortcuts](shortcuts.md#in-a-right-click-menu)).

Some rows have no menu of this kind:

- A right-click on a branch label opens that branch's own menu, as before. A right-click on a tag
  label opens the commit's menu.
- The **Uncommitted changes** row and the stash rows have no menu.
- While the graph is being read again, a right-click opens nothing, because the branches are not
  known yet.

## What stays in the graph

The graph keeps every commit that something you can still see leads to. A commit of a hidden
branch stays when another shown branch, a tag, a stash or the checked-out commit (`HEAD`) also
reaches it. So:

- The history of the branch you are on always stays, because `HEAD` reaches it, even when you hide
  that branch or solo another one.
- Commits that a tag reaches stay. In a repository with many tags, hiding a branch may remove
  fewer rows than you expect.
- The label of a hidden branch is not drawn, even on a commit that stays.

The rows that remain close up and the lanes are laid out again for them. When the selected commit
is hidden, nothing is selected any more; when some commits of a [selection of
several](graph.md#select-several-commits-and-compare-them) are hidden, the others stay selected.

Tags and stashes cannot be hidden: they have no eye, no menu and no icons.

## See what is hidden

While at least one branch is hidden:

- In the branches panel, a hidden branch's row is dimmed and always shows a closed eye. A remote's
  row shows it when all of its branches are hidden.
- A thin row under the **Filter** box says how many are hidden, such as **3 branches hidden**
  (or **1 branch hidden**), followed by **Show all**.
- The status bar shows a closed eye and the same count, and its commit count reads
  **X of N commits loaded**: the commits the graph shows, of all that are loaded. With nothing
  hidden it reads **N commits loaded**, as always. Hiding a branch whose commits another branch
  still shows leaves the two numbers equal.
- In the details panel, the chip of a hidden branch is dimmed and its eye is closed.

## Show the branches again

- **One branch:** click its closed eye in the branches panel or on its chip in the details panel,
  or right-click it and choose **Show**.
- **Every branch:** click **Show all** in the thin row under the **Filter** box, choose
  **Show all** in the right-click menu of any branch, or run **Show all branches** in
  gitMedussa's finder (the box over the window that **Cmd+P** (macOS) or **Ctrl+P** (Windows)
  opens). The menu item and the command are greyed out while nothing is hidden.

## When you jump to a hidden commit

A click on a hidden branch's own row in the branches panel does nothing.

Two other ways of going to a commit can lead to one that is hidden: choosing a hidden branch in
the finder, and **Show in graph** on the [file history screen](file-history-and-blame.md).
gitMedussa then opens a small dialog, **This commit is hidden**, which says
**Only branches you have hidden lead to it. Show all branches to go to it.** It offers two buttons:

- **Keep hidden** closes the dialog and changes nothing.
- **Show all** shows every branch and goes to the commit.

**Escape**, or a click outside the dialog, is the same as **Keep hidden**.

## Search and hidden branches

**Search commits** looks only at the commits the graph shows. A commit that is hidden is never a
match; show the branches again to find it.

## What is remembered

Hidden branches belong to the repository's tab while it is open: each tab has its own. They stay
hidden when the repository changes and the graph is read again, and when you switch to another tab
and back, because switching tabs does not read the graph again. They are not saved: when
gitMedussa starts again, or the tab is closed and opened again, every branch is shown. A hidden
branch that is deleted is forgotten.
