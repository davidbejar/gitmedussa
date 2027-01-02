# A tour of the window

This page shows what gitMedussa 0.6.2 is, how to open a repository, and what each part of the
window is for. Read it first if you have just installed gitMedussa.

## What gitMedussa is, and what it is not

gitMedussa is a read-only Git history viewer for Apple Silicon Macs and Windows PCs. It shows a
repository's commit graph, the details and diffs of each commit, your uncommitted changes, and the
history and blame of a file, with several repositories open in tabs. It is built to stay fast on repositories of about 100,000 commits (see [The commit graph](graph.md#on-a-very-large-history)). Linux is not supported.

**It cannot change a repository.** Version 0.6.2 cannot commit, stage, check out, fetch, pull or
push. This is its main limit today. The greyed-out buttons and commands you see mark the actions
planned for later.

**That also makes it safe to explore.** Every Git command gitMedussa runs only reads: it lists the
history, reads files and diffs, and asks Git for the status and the blame. It never commits,
checks out, fetches, pulls, pushes, merges, stashes or deletes anything. Its status checks do not
take Git's optional lock on the index, so they do not get in the way of Git in your terminal. The
only file it writes is its own settings file, kept outside your repositories (see
[Settings](settings.md)).

Outside its window, gitMedussa only copies text to the clipboard when you ask, opens the project's
web page in your browser or its own third-party notices file from the About card (see
[See the version](#see-the-version)), and opens the system's folder picker.

The project builds gitMedussa in four **milestones**. Milestone 1 is this read-only viewer and will
be version 1.0.0. Milestone 2 adds writing: stage, commit, create and switch branches, fetch, pull
and push. Milestones 3 and 4 add right-click and drag-and-drop actions, a merge conflict tool and
interactive rebase. The [roadmap](../project/roadmap.md) sets no delivery dates. Everything that
is missing today is in [What is not there yet](limits.md).

## The window at a glance

<figure markdown="span">
  ![The gitMedussa window with its tab bar, toolbar, branches panel, commit graph, collapsed details panel and status bar, numbered 1 to 6](../assets/screens/overview-callouts.png)
  <figcaption>The main window: (1) tabs, (2) toolbar and search, (3) branches panel, (4) commit graph, (5) details panel, here collapsed into its strip, (6) status bar.</figcaption>
</figure>

| # | Part | What it is for |
|---|---|---|
| 1 | **Tab bar** | One tab for each open repository, and a **+** after the last one to open another. See [Repository tabs](tabs.md). |
| 2 | **Toolbar** | The repository and branch you are on, the **Refresh** button and the **Search commits** box. |
| 3 | **Branches panel** (left) | Your local branches, remote branches, stashes and tags. A click jumps to the commit. |
| 4 | **Commit graph** (centre) | The whole history, one row per commit, with coloured lines for the branches. See [The commit graph](graph.md). |
| 5 | **Details panel** (right) | What the selected commit, stash or set of uncommitted changes contains, or the comparison of several selected commits. Until you select a commit it is folded to a narrow strip, as in the picture. Click a file there to see its diff. See [Commit details and diffs](commit-details-and-diff.md). |
| 6 | **Status bar** | The repository's folder, the branch, how many commits are loaded, and short notes. |

The interface is dark; there is no light theme.

## Open a repository

<figure markdown="span">
  ![The gitMedussa welcome screen with an Open repository button](../assets/screens/welcome.png)
  <figcaption>With no repository open, the window offers to open one.</figcaption>
</figure>

A repository opens in a tab of its own. Any of these opens one:

- **The welcome screen.** With no tab open, the window says
  **Open a folder that contains a Git repository.** Click **Open repository**.
- **The menu (macOS).** **File > Open Repository…**
- **The keyboard.** **Cmd+O** (macOS) or **Ctrl+O** (Windows).
- **The tab bar.** Click **+** after the last tab.
- **gitMedussa's finder.** The finder is a box over the window that jumps to a branch, a file, a
  repository or a command; it is not the macOS Finder. Press **Cmd+P** (macOS) or **Ctrl+P**
  (Windows) and choose **Open repository…**, or one of your recent repositories (listed as
  **Recent ·** and its path). See [Search and the finder](search-and-finder.md).

When the system's folder picker opens, choose the repository's top folder (the one that holds
`.git`) or any folder inside it. Opening a repository that is already open switches to its tab. A
folder inside an open repository counts as that repository, unless it is a repository of its own.

At start, gitMedussa reopens the tabs you had open when you last quit. You cannot drag a folder
onto the window to open it.

### When a folder does not open

gitMedussa says why in the centre of the window. The headings are:

| Heading | What it means |
|---|---|
| **This folder is not a Git repository** | Choose the main folder of a repository, the one that contains a `.git` folder. |
| **Git was not found on this computer** | gitMedussa uses the Git installed on the computer and found none. See [When Git is not found](install.md#when-git-is-not-found). |
| **Git is too old** | The installed Git is older than 2.31.0. Update Git. |
| **Git does not trust this folder** | The folder belongs to another user account. The message shows the `git config --global --add safe.directory` command to run once if you trust it. |
| **This repository format is not supported yet** | The repository uses SHA-256 object names, which gitMedussa does not read. |
| **Git did not answer** | Git stopped responding. Try again, or open the folder again. |
| **Git stopped with an error** | A Git command failed. The message names the command and what Git reported. |
| **Git could not be run** | The system could not start Git. The message names the command and the system's answer. |
| **gitMedussa could not understand Git** | Git's output was not what gitMedussa expected. The message names the command. |
| **The request was cancelled** | The Git request was cancelled before it finished. The message names the command. |

The page has a **Retry** button and an **Open another folder** button. If only part of the history
loaded before an error, the status bar says **History is incomplete.** and the page offers
**Show the rows loaded**.

### A hint for very large histories

When a repository has at least 10,000 commits and no commit-graph file (a file Git can build to
speed up reading history), a strip above the graph says
**This repository has no commit-graph file, so its history loads slower.** It shows the command
`git commit-graph write --reachable` with a **Copy** button. gitMedussa never runs it for you: run
it yourself in the repository's folder if you want the speed. The strip can be closed.

## It keeps itself up to date

gitMedussa watches the repository's files and its `.git` folder. When you edit a file, commit,
switch branches or fetch in another program, the window updates by itself: the uncommitted
changes, the branches and the graph follow without a reload. The selected commit stays selected;
if it no longer exists, the checked-out commit is selected instead.

- **On macOS** it updates while any part of the window is visible. A fully covered window
  catches up once when it comes back.
- **On Windows** it updates only while gitMedussa is the active window. A minimised, hidden or
  inactive window catches up once when you come back to it.
- **Refresh by hand** with the toolbar's **Refresh**, **View > Refresh** on macOS, **Cmd+R**
  (macOS), or **Ctrl+R** or **F5** (Windows).

When a repository cannot be watched (a network drive, for example), the status bar says
**Automatic refresh is off for this repository. Use Refresh.**

When Git takes more than 30 seconds without answering a command you started, gitMedussa asks
**Git is not answering. Keep waiting or stop?** with **Keep waiting** and **Stop**. Nothing is
stopped until you choose.

## The toolbar

From left to right:

- **The repository and branch.** The name of the repository's folder over the name of the branch
  you are on. It is greyed out: switching branches is not built yet.
- **Seven greyed-out buttons.** **Undo**, **Redo**, **Pull**, **Push**, **Branch**, **Stash** and
  **Pop** show where those actions will be; none of them works in 0.6.2.
- **Refresh.** Reads the repository again now. You rarely need it, because gitMedussa follows
  changes by itself (see [It keeps itself up to date](#it-keeps-itself-up-to-date)).
- **Search commits.** Marks the commits that match what you type. See
  [Search and the finder](search-and-finder.md).
- **The last button**, a greyed-out **…**, is where settings will go. There is no settings
  screen yet.

## The branches panel

<figure markdown="span">
  ![The branches panel filtered by "feat": local branches in folders with a tick on the current branch, then remote branches and the stashes](../assets/screens/left-panel.png)
  <figcaption>The branches panel: local branches in folders, then remotes, stashes and tags (here narrowed by the filter box to names containing "feat").</figcaption>
</figure>

The branches panel lists the repository's names in four sections, **LOCAL**, **REMOTE**,
**STASHES** and **TAGS**, each with its count.

- Branch names that contain `/` are grouped into folders: `feature/login` sits in a `feature`
  folder.
- The branch you are on has a tick. When no branch is checked out, the top of **LOCAL** has a row
  such as **HEAD (detached at 1a2b3c4)**.
- **REMOTE** has one group per remote, such as `origin`.
- A local branch that follows a remote branch shows how many commits it is ahead (an up arrow and
  a number) and behind (a down arrow and a number). The tooltip spells this out, for example
  "2 commits ahead of its upstream". The word **gone** means the remote branch it followed no
  longer exists. The counts are worked out in the background after the panel appears.
- Names are sorted alphabetically with folders first, tags by version number with the highest
  first, and stashes newest first.

To use it:

- **Click** a branch, tag or stash to scroll the graph to its commit, select it and show its
  details. A double-click does nothing more: checking out is not built yet.
- **Click** a section, a folder or a remote to fold or open it. The first time a repository is
  opened, **LOCAL** is open and the other sections are folded. What you fold is remembered for
  each repository.
- **Type in Filter** to keep only the names that contain your text (ignoring case).
- **Hide a branch** in the graph with the eye that appears at the right of its row under the
  pointer, or right-click it for **Hide**, **Solo** and **Show all**. (You can also right-click a
  commit's row in the graph.) A hidden branch's row is dimmed, and a thin row under **Filter**
  counts the hidden branches and offers **Show all**. See
  [Hide and solo branches](hide-and-solo.md).
- **Hide the whole panel** with the side-bar button at the right of the **Filter** row, or with
  **Cmd+B** (macOS) or **Ctrl+B** (Windows). See [Panels and layout](panels-and-layout.md).

## The status bar

The status bar shows, from left to right:

- the repository's folder;
- the branch, or **HEAD detached at** and a short hash;
- the commits loaded: **Loading commits…**, then a count such as **900 commits loaded…** while the
  history comes in, and the same count without the dots once all of it has arrived. While
  branches are hidden it reads **X of N commits loaded**: how many commits the graph shows, of all
  that are loaded;
- a note when there is something to say, such as
  **Automatic refresh is off for this repository. Use Refresh.**;
- while branches are hidden in the graph, a closed eye and how many, such as
  **2 branches hidden**.

The **100%** at the right end is greyed out: zooming is not built.

## Follow a file and see who wrote a line

Right-click a file in the details panel and choose **File history** to see every commit that
changed it, or **File blame** to see who last changed each line. See
[File history and blame](file-history-and-blame.md).

## See the version

The About card shows the logo, the name, the version and the build, as **Version 0.6.2** followed
by a short commit hash in brackets, a link to the project on GitHub and the link **Third-party
notices**, which opens the file that lists the [third-party software](../security/third-party-software.md)
in the program, with your system's program for text files. A build that was not installed has no
such file, and the card then says so. Open the card with
**gitMedussa > About gitMedussa** on macOS, or with the finder command **About gitMedussa** on both
systems. **Escape** or a click outside the card closes it.

## Reference: the command line

The command line is an option for developers. Give a folder after the program's full path. The
installers do not add `gitmedussa` to your `PATH`.

- On macOS the program is `/Applications/gitMedussa.app/Contents/MacOS/gitmedussa`.
- On Windows it is `%LOCALAPPDATA%\Programs\gitMedussa\gitmedussa.exe`.

The folder opens in addition to the tabs gitMedussa restores.

The program also accepts `--version`, which prints `gitMedussa` and the version, and exits. Its
other options are for the project's developers. An argument that starts with `-` is never taken
as a folder: an unknown one prints an error and no window opens. On Windows the program has no
console, so neither message is visible there.
