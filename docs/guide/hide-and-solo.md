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
- **The right-click menu.** Right-click a branch row in the branches panel, or a branch label in
  the graph (the full graph, or the labels column of the one-column graph beside a diff), and
  choose **Hide**.
- **The details panel.** When the selected commit has branch labels, the panel lists them as chips
  under the message. Each branch chip has two small icons: the eye hides the branch, the
  viewfinder solos it. Their tooltips say **Hide from the graph** and **Show only this branch**; on a
  hidden branch the eye's tooltip says **Show in the graph**.
  When the selected commit has no branch (no label at all, or only tags), a dimmed eye and a dimmed
  viewfinder stand after the chips; their tooltip says **This commit has no branch**, and clicking
  them does nothing.

## Solo a branch

**Solo** shows one branch and hides every other local and remote branch. Choose **Solo** in the
right-click menu of a branch, or click the viewfinder on its chip in the details panel.

Solo is a shortcut for hiding the others; it keeps no state of its own. A branch made after you
soloed, by a fetch or in your terminal, is shown.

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
  **X of N commits loaded**: the commits the graph shows, of all that are loaded.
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
