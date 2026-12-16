# Commit details and diffs

This page shows what the details panel on the right tells you about a commit, a comparison of two
commits, your uncommitted changes and a stash, and how to read the diff of a file. It also covers the diff's three layouts,
its switches, and how large and binary files are handled.

## See what a commit changed

<!-- picture: replace details.png: the details panel of a commit that carries branch labels, showing the new row of label chips with their hide and solo icons under the message -->
<figure markdown="span">
  ![The details panel showing a commit's hash, parents, author, date, message and its changed files as a tree](../assets/screens/details.png)
  <figcaption>The details panel: who, when, why, and which files changed.</figcaption>
</figure>

Click a commit in the graph. The details panel opens on the right with:

- **Commit**: the full hash, with a **Copy** button. After a click it shows a tick and **Copied**
  for a moment.
- **Parent** or **Parents**: the short hash of each parent. Click one to jump to it in the graph.
  The panel says **Merge commit** above the hash when there are two parents or more.
- **Author** and **Date**: the date in full, such as "Monday, Nov 30, 2026 at 09:12", in the
  author's own time zone.
- **Committer**, only when it is not the author.
- **The message**, whole, in a block that scrolls when it is long.
- **The labels**, when branches or tags point at the commit: one chip each, under the message. A
  branch chip has two small icons, an eye that hides the branch in the graph and a viewfinder that
  shows only that branch; a tag chip has none. A hidden branch's chip is dimmed, with a closed eye
  that shows it again. See [Hide and solo branches](hide-and-solo.md).
- **A line of counts**: how many files were added, modified and deleted (for example
  **3 added**, **5 modified**, **0 deleted**), and how many were renamed when there are any.
- **The changed files**, with the number of files over the list.

When the message ends with `Co-authored-by:` lines, a **Co-authors** line lists the names, each
once, up to 30, then **and 12 more** (for example). It appears a moment after the rest, because the
co-authors are read when the commit is selected and not with the history. A message longer than
256 KB names none. A comparison of several commits has no such line.

A merge commit is compared with its first parent: the files listed are what the merge brought into
that branch.

### The list of changed files

Each row shows a mark for the kind of change (added, modified, deleted, renamed, or type changed),
the folder in grey and the file name, and at the end the lines added and removed, such as
`+12 −3`. A binary file says **binary** instead of counts. A short note marks the changes that are
not about content: **symlink**, **submodule**, **mode** (only the file's mode changed) and
**type** (a file became a link, for example). Hover over a row to see the whole path; for a
renamed file the tooltip shows the old and the new path.

The **Path** and **Tree** switch above the list chooses how the files are laid out:

- **Path**: one row per file, with its folder.
- **Tree**: a row for each folder, then its files.

The choice is remembered, separately for commits, for uncommitted changes and for stashes.

**Keys.** A click on a file gives its list the keyboard (a click on a folder row or on blank space
in the panel gives it back to the graph or the open diff). With the list holding the keyboard,
**Down** (or **J**) and **Up** (or **K**) mark the next and the previous file, skipping folder
rows; **Enter** opens the marked file's diff; with a diff open, moving to another file opens that
file's diff, and the list keeps the keyboard. **Right** or **Tab** gives the keyboard to the open
diff, **Left** goes back to the graph (the diff stays open), and **Escape** closes the diff and
goes back to the graph. See [Keyboard shortcuts](shortcuts.md#in-a-file-list). The lists of a
comparison, a stash and the uncommitted changes work the same. You can also use the mouse, or the
**FILES** group of gitMedussa's finder (the box over the window that **Cmd+P** (macOS) or
**Ctrl+P** (Windows) opens; not the macOS Finder; see
[Search and the finder](search-and-finder.md#jump-with-the-finder)).

## See your uncommitted changes

Select the **Uncommitted changes** row at the top of the graph (it is there only when the working
folder has changes). The details panel shows how many changes there are in all, then three lists:

| List | What it holds | When empty |
|---|---|---|
| **Staged** | Files in the index that differ from the checked-out commit | **No staged changes** |
| **Unstaged** | Tracked files changed on disk, files with conflicts included | **No unstaged changes** |
| **Untracked** | Files Git does not track | **No untracked files** |

- Each list shows at most 1,000 files, then a row **and N more**. The counts on the graph's row
  are always exact.
- An untracked folder is one row with a chevron. Click it to list its files.
- Ignored files are never shown.
- During a merge, rebase, cherry-pick, revert or patch apply, the panel says so. Files with
  conflicts are not marked specially.
- A file that depends on a program named in the repository's settings (a Git LFS file, or a file
  with a custom text encoding) is still listed when Git reports that it changed. Its diff says it
  is not available.

Click a file to see its diff. Nothing here can stage, unstage or discard: those actions are
planned for milestone 2, which adds writing ([What is not there yet](limits.md)).
The file lists here have the same keys and the same finder group as the other lists (see
[The list of changed files](#the-list-of-changed-files)).

## See what a stash holds

Select a stash row in the graph, or click the stash in the branches panel. The details panel says
**Stash** and shows the stash's message, its **Date** and its **Branch** (the branch it was made
on), then one list of every file the stash holds, the untracked files it saved included. It shows
at most 1,000 files, then **and N more**.

Click a file to see its diff against the commit the stash was made on.

## Compare two commits

Select two commits or more in the graph with **Cmd-click** (macOS) or **Ctrl-click** (Windows), or
a range with **Shift-click** ([The commit graph](graph.md#select-several-commits-and-compare-them)).
The details panel then shows one comparison, from the oldest selected commit to the newest:

- a heading, **Comparing 3 commits** (with the number of commits selected);
- the two ends, each on one line with its short hash, the author's initials, the first line of its
  message and how long ago it was made: the newest on top, an arrow pointing up, and the oldest
  below;
- the line of counts and the list of changed files, as for one commit, with the same **Path** and
  **Tree** switch.

The files are what changed between the two ends' contents: the changes the oldest commit itself
made are not included, and the commits in between do not matter. When the two ends hold exactly the
same files, the panel says **No differences**. Adding or removing a commit between the two ends
changes only the count in the heading.

A comparison shows no message, no author or date block and no label chips.

A stash can be an end. A comparison uses the stash's own files, not the untracked files it saved;
when an end is a stash that saved untracked files, a note under the heading says
**Untracked files of the stash are not compared.** The **Uncommitted changes** row cannot be part
of a comparison.

Click a file to see its diff from the oldest end to the newest. With a diff open, changing the
selection keeps the diff when the new comparison or commit changed the same file. The right-click
menu's **File history** and **File blame**, and a file's clock icon, open the file's history at the
newest end.

## Open a diff

<!-- picture: replace open-commit-diff.webp (and README's open-commit-diff.gif): the 0.6.0 one-column graph has the edge line, the tiny stash snake instead of the dashed square, and new panel widths (not inspected) -->
<figure markdown="span">
  ![Animation of selecting a commit and opening the diff of one of its files](../assets/screens/open-commit-diff.webp)
  <figcaption>One click shows what a commit changed; another shows the lines.</figcaption>
</figure>

Click a file in the details panel, or find it in the finder's **FILES** group (**Cmd+P** or
**Ctrl+P**) and press **Enter**. The diff takes the centre of the window, and the graph
shrinks to a one-column graph beside it.

A diff shows one file at a time. To see another file of the same commit, click it in the details
panel.

You can also move between the files with the keys: **Down** and **Up** while the list has the
keyboard (see [the file list's keys](shortcuts.md#in-a-file-list)).

The diff's header shows the kind of change, the path (for a rename, the old path, an arrow, then
the new path), a **History** button that opens the [file's history](file-history-and-blame.md)
when there is one, and a close button (**✕**).

To close the diff, press **Escape**, click **✕**, or click the selected row in the graph (the
row stays selected).

Selecting another commit keeps the diff open and shows the same file in that commit, when that
commit changed it; otherwise the diff closes. Selecting the **Uncommitted changes** row, a stash or
nothing closes the diff, and so does selecting anything while a stash's file is shown.

To scroll the diff with the keyboard, the diff must have the keyboard: press **Right** or **Tab**
in the file list, or click in the diff. Then **Up** and **Down** scroll a line, **Page Up** and
**Page Down** a page, and **Home** and **End** go to the start and the end. **Left** gives the
keyboard back to the file list.

Right after a click on a file, the file list still has the keyboard, not the diff: **Up** and
**Down** move to the previous or next file instead of scrolling. **Page Up**, **Page Down**,
**Home** and **End** scroll the open diff by the same amounts as when the diff has the keyboard,
and the list keeps the keyboard. With no diff open they do nothing. Press **Right** or **Tab** to
scroll by line.

## Choose how a diff looks

<!-- picture: replace diff-split.png: the same split diff at the 0.6.0 defaults (details panel of 330 points, the one-column graph with its edge line) -->
<figure markdown="span">
  ![A diff in the split layout, old lines on the left and new lines on the right, with the changed words marked](../assets/screens/diff-split.png)
  <figcaption>The split layout with word diff: the changed words stand out inside the changed lines.</figcaption>
</figure>

The bar under the header has four controls. All four choices are remembered.

| Control | Choices | What it does |
|---|---|---|
| Layout | **Unified**, **Split**, **Inline** | **Unified**: old and new lines in one column. **Split**: old and new side by side. **Inline**: each changed line shown once, with the removed and added words marked inside it. |
| **Word diff** | on or off | Marks the words that changed inside a changed line. In the **Inline** layout it is always on, and the box is checked and locked. |
| **Ignore whitespace** | on or off | Compares lines without their spaces, tabs and line ends, as Git's `-w` option does. A file whose only changes are in whitespace then says so. |
| Range | **Hunks**, **Whole file** | **Hunks** shows each change with three lines around it. **Whole file** shows the entire file with the changes in place. |

<!-- picture: replace diff-inline.png: the same inline diff at the 0.6.0 defaults (details panel of 330 points, the one-column graph with its edge line); not inspected, taken with diff-split.png -->
<figure markdown="span">
  ![A diff in the inline layout, each changed line shown once with its removed and added words marked](../assets/screens/diff-inline.png)
  <figcaption>The inline layout: one line for each change, with the removed and added words marked inside it.</figcaption>
</figure>

Most of these choices are also in the command palette (gitMedussa's finder showing commands only,
opened with **Cmd+Shift+P** or **Ctrl+Shift+P**): **Diff layout: unified**, **Diff layout: split**,
**Diff layout: inline**, **Turn word diff on**, **Ignore whitespace in diffs** and their opposites
([Search and the finder](search-and-finder.md#commands-that-run)). **Hunks** and **Whole file**
have no command: use the bar.

Word marks are left out where they would cost too much: in a block of more than 64 changed lines,
and on a line longer than 4,096 bytes or 1,024 tokens (words and symbols).

Lines longer than the view scroll sideways; they do not wrap. A line longer than 4,096 bytes is cut
and ends with a note such as **… 995 more bytes not shown**. Tabs are four columns wide. The diff
uses Menlo on macOS and Consolas on Windows, and has no syntax colouring.

The diff is computed by gitMedussa itself, not by `git diff`, so a diff program or a text
conversion set up in your Git configuration is never run.

The **Stage file** and **Discard** buttons, and the buttons on each change of an uncommitted
file, are greyed out: staging is not built yet.

## Large files

If a file's old and new versions together have more than 20,000 lines or 5 MiB, gitMedussa waits
for you to ask before it compares them. (MiB and GiB are binary units: 1 MiB is 1,048,576 bytes.)
The diff area then says **This file is too large to compare unasked**, gives the
size and line count of each side, and offers **Load anyway**. Click it to compare the file.

Some files are too large even then: more than 500,000 lines for both sides together, or more than
1 GiB on one side. The diff area says **This file is too large to show** and
**That is beyond what gitMedussa can compare, even when asked.**

## Binary files

A binary file is not shown as lines. The diff area says **Binary file added**,
**Binary file changed** or **Binary file deleted**, and lists for each side its size, its Git hash
and its MD5 checksum. The MD5 is worked out only when you click **Compute MD5**. Images are not
previewed.

## Other cases the diff explains

| What you see | Why |
|---|---|
| **The file was renamed. The content is the same.** | A rename with no change inside |
| **The file mode changed from** … **The content is the same.** | Only the file's permissions changed |
| **The only differences are in whitespace, which is ignored.** | **Ignore whitespace** is on and nothing else changed |
| **Submodule** followed by two short hashes | A submodule moved to another commit; its contents are in its own repository |
| **This diff is not available because the file uses a filter.** | The file needs a program named in the repository's settings, such as Git LFS |
| **This diff is not available because the file uses a custom encoding.** | The repository says the file is stored in another text encoding |
| **The contents of this file are not in this repository (a shallow or partial clone).** | The clone did not download that version |
| **This diff is not available because the file is no longer in the working folder.** | The file was deleted on disk since the list was read |

## The right-click menu on a file

<figure markdown="span">
  ![The right-click menu on a changed file, with File history, File blame and Copy file path](../assets/screens/context-menu.png)
  <figcaption>Right-click a file for its history, its blame or its path.</figcaption>
</figure>

Right-click a file in any list of the details panel (a commit's files, the uncommitted lists, a
stash's files, a comparison's files) to open a small menu. The only other right-click menu is the
one on branches ([Hide and solo branches](hide-and-solo.md)).

| Item | What it does | When it is greyed out |
|---|---|---|
| **File history** | Opens the [file history](file-history-and-blame.md) at this commit, in the Diff view | For a stash's files; for an uncommitted file the checked-out commit does not have (a new file, or a conflict in which your side deleted it); in a repository with no commit yet |
| **File blame** | Opens the file history in the File view with blame on | As **File history**, and also for a submodule, and for a file this commit deleted |
| **Copy file path** | Copies the file's path, from the top of the repository with forward slashes (the new path for a rename) | For a path that is not valid UTF-8 text |

Move with **Up** and **Down**, choose with **Enter**, close with **Escape**. No key opens the menu.
