# File history and blame

This page shows how to follow one file back through the history, and how to see who last changed
each line of it (its blame). Both happen on the file history screen, which takes the place of the
graph until you close it.

## The quick path to a blame

1. Select a commit that changed the file, or the **Uncommitted changes** row if you are editing it.
2. In the details panel, right-click the file and choose **File blame**.
3. The file opens with a gutter that names, for each block of lines, the author and the commit.

History and blame open only from a list of changed files in the details panel. To blame a file
that the selected commit did not change, first select a commit that changed it. There is no list
of all the files of a commit, and gitMedussa's finder (the box over the window that jumps to a branch, a file, a repository or a command; not the macOS Finder) does not open histories.

<!-- picture: history-blame-anim | animation: right-click a file row, choose File blame, the file history screen opens in the File view and the gutter fills in block by block, then Detect moved lines is switched on | alt: Animation of opening a file's blame and watching the gutter fill in | caption: The blame appears block by block as Git works it out. -->

<!-- picture: history-blame | still, used only if the history-blame-anim animation is not made: the file history screen of a long file, the list of commits on the left, the File view on the right with blame complete, a long block scrolled so that its entry is pinned at the top of the gutter, and both Detect switches visible | alt: The file history screen with the list of commits on the left and the file with its blame gutter on the right | caption: The file history: every commit that changed the file, and who wrote each line. -->

## Open a file's history

There are four ways, all from a file listed in the details panel:

| Way | Opens in |
|---|---|
| The **History** button in the header of the file's open diff | The Diff view |
| The clock icon at the right end of a file's row, shown on the row under the pointer | The Diff view |
| Right-click the file, then **File history** | The Diff view |
| Right-click the file, then **File blame** | The File view, with blame on |

The clock icon is shown on the files of a commit and on the **Staged** and **Unstaged** lists of
the uncommitted changes. Stash files and new files (untracked, or staged but not in the checked-out commit) have
no history.

The screen's header says **File history** and the file's path, with a close button (**✕**) at the
right.

## Read the list of commits

The list on the left holds the commits that changed the file. It starts at the commit you came
from and goes back in time.

- **Each entry** shows the commit's message and a second line with the date and the author. When
  it applies, the second line also says what happened to the file: **Added**, **Deleted**,
  **Renamed from** and the old path, **Copied from** and the old path, or **as** and the old path
  when the file had another name at that commit.
- **Renames are followed**: the list goes on under the file's old name.
- **A merge** appears only when it changed the file compared with its first parent.
- **More arrives as you scroll**: the end of the list says **Loading older commits…** and, once
  the first commit of the file is reached, **End of history**.
- **Later commits.** When the file was changed again after the commit you came from, on the
  branch you are on, a line at the top says **Show 3 later commits** (with the real number).
  Click it to add them above, newest first. The commit you came from stays selected.

Select an entry with a click, or with **Up**, **Down**, **Page Up**, **Page Down**, **Home** and
**End**. A strip over the right side names the selected commit and offers **Show in graph**.

### The "Uncommitted changes" entry

When the file on disk differs from the checked-out commit, the list starts with an extra entry,
**Uncommitted changes**, with a dashed **WIP** marker and the line **On disk · not committed**.
Its Diff view compares the file on disk with the checked-out commit (staged and unstaged changes
together); its File view shows the file on disk. It follows your edits as you save them.

## Switch between the Diff view and the File view

<!-- picture: history-diff | the file history screen in the Diff view: the list of commits on the left with one entry selected, the strip with Show in graph, and that commit's diff of the file on the right | alt: The file history screen with the list of commits on the left and one commit's diff of the file on the right | caption: The Diff view: what each commit changed in this one file. -->

A switch in the header chooses what the right side shows for the selected commit:

- **Diff view**: what that commit changed in the file, in the same diff as in the rest of the
  application, with its layout and switches ([Commit details and diffs](commit-details-and-diff.md#choose-how-a-diff-looks)).
- **File view**: the whole file as it was after that commit, with line numbers.

The File view scrolls with **Up**, **Down**, **Page Up**, **Page Down**, **Home** and **End**.

## See who wrote a line

<!-- picture: blame-gutter | a close-up of the File view with blame complete: the gutter with initials, names, ages and short hashes, the coloured bands at its edge, and the tooltip of one entry showing the commit's message, author and date | alt: The blame gutter beside the file, one entry per block of lines, with a tooltip showing a commit's message | caption: The blame gutter: who changed each block of lines, how long ago, and in which commit. -->

1. Right-click the file in the details panel and choose **File blame**. Or open its history and
   tick **Show blame**; in the Diff view, ticking it switches to the File view.
2. A gutter appears at the left of the lines and fills in as Git works out each block.

For each block of lines that came from the same commit, the gutter shows the author's initials,
the author's name, how long ago the commit was made (such as "5h ago") and the commit's short hash.
A thin coloured band at the gutter's edge marks the block; the colour belongs to the commit, so the
same commit has the same colour in every file.

Hover over an entry for the commit's message, its author and date, and, when the lines were moved
from another file, that file's name. Click an entry to select that commit in the list, when the
list holds it.

Lines in the **Uncommitted changes** entry that are not committed yet say **Not committed yet**.

When a block is longer than the screen and its first line has scrolled off the top, its entry stays
pinned at the top of the gutter until the next block pushes it away.

The bar above the file shows where the blame stands: **Blame starts soon**, **Blaming:** with the
lines done so far, **Blame stopped** or **Blame failed**. While it runs, **Stop** ends it. The blame
starts a moment after you stop on an entry, so moving quickly through the list does not start a Git
run for every entry. Closing the file history or selecting another commit stops the blame.

### Find lines that moved or were copied

Two switches beside **Show blame** ask Git to look further:

- **Detect moved lines**: lines moved within the file keep their original author.
- **Detect copied lines**: lines copied or moved from other files keep their original author.
  This takes longer. Ticking **Detect copied lines** also ticks **Detect moved lines** and locks
  that box, as Git does.

Both are off each time gitMedussa starts, and are not remembered.

The gutter's width can be dragged: see [Panels and layout](panels-and-layout.md). When it is
narrow, the "ago" is hidden to leave room for the name.

## Blame a file you are editing

Right-click the file in the **Staged** or **Unstaged** list of the uncommitted changes and choose
**File blame**. The file history opens with the **Uncommitted changes** entry selected, in the File
view with blame on: the lines you changed say **Not committed yet**, and the others name the commit
they came from.

## Leave the file history

- **Escape** (when the list or the File view has the keyboard) or the **✕** in the header returns
  to the graph exactly as you left it.
- **Show in graph** closes the file history and selects the commit in the graph.
- Putting the caret in the **Search commits** box (**Cmd+F** (macOS) or **Ctrl+F** (Windows), or
  a click) also closes it.

## Limits

- History and blame open only from a list of changed files (see
  [The quick path to a blame](#the-quick-path-to-a-blame)).
- The File view uses the diff's size limit and its **Load anyway** button
  ([Large files](commit-details-and-diff.md#large-files)), and does not show binary files.
- Lines longer than 4,096 bytes are cut, with a mark.
- There is no syntax colouring.
- Names in the blame follow the repository's `.mailmap` file: Git applies it and it cannot be
  switched off. The graph does not use `.mailmap`, so a name in the gutter can differ from the
  same author's name in the graph.
- Renames made on other branches are not followed for the later commits.
- A file that needs a filter (Git LFS, for example) or uses a custom text encoding is not shown
  from disk for blame.
- On Windows, file names that contain a colon are refused.
- The file history and blame were tried with Git 2.54 only, not with Git 2.31.0, the oldest Git
  gitMedussa accepts.
- Blame takes as long as Git takes; see the measurement below.

## Reference: timings and memory

- The blame starts 200 ms after a file is shown, or 1 second after an automatic refresh.
- The gutter hides the "ago" below about 207 points.
- Every entry of the list is kept in memory: about 15.8 MB for 100,000 entries.
- Blame was measured once, on an Apple M1 Pro with Git 2.54, on a real file of 13,462 lines with
  2,815 commits in a repository of 41,203 commits. Git's first output came after about 25 ms and the
  whole blame took 3.1 s; with **Detect moved lines** 5.6 s; with **Detect copied lines** 13.7 s,
  when the Git process used about 600 MB of memory. The figures are recorded with the project's
  [decisions of 2026-12-11](../architecture/decisions.md#decisions-of-2026-12-11-interview-for-iteration-5-file-history-and-blame).
