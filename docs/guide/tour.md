# A tour of the window

What each part of the gitMedussa window is for, how to open a repository, and why nothing you do in
gitMedussa 0.5.1 can change your repository. Read this first if you have just installed it.

## The window at a glance

<!-- picture: overview | the main window with two or three tabs, the branches panel open with branch folders and a tick, the graph with crossing lanes, labels and avatars, the Uncommitted changes row with the snake head at the top, nothing selected so the details panel is the Details strip; each part numbered 1 to 6 as in the table below | alt: The gitMedussa window with its tab bar, toolbar, branches panel, commit graph, collapsed details panel and status bar, numbered 1 to 6 | caption: The main window: (1) tabs, (2) toolbar and search, (3) branches panel, (4) commit graph, (5) details panel, here folded into its strip, (6) status bar. -->

| # | Part | What it is for |
|---|---|---|
| 1 | **Tab bar** | One tab for each open repository, and a **+** after the last one to open another. See [Repository tabs](tabs.md). |
| 2 | **Toolbar** | The repository and branch you are on, the **Refresh** button and the **Search commits** box. |
| 3 | **Branches panel** (left) | Your local branches, remote branches, stashes and tags. A click jumps to the commit. |
| 4 | **Commit graph** (centre) | The whole history, one row per commit, with coloured lines for the branches. See [The commit graph](graph.md). |
| 5 | **Details panel** (right) | What the selected commit, stash or set of uncommitted changes contains, and the diff of a file. See [Commit details and diffs](commit-details-and-diff.md). |
| 6 | **Status bar** | The repository's folder, the branch, how many commits are loaded, and short notes. |

The window opens at 1280 by 800 points, centred, and can be made no smaller than 1000 by 600. The
interface is dark; there is no light theme.

## The toolbar

From left to right:

- **The repository and branch.** The name of the repository's folder over the name of the branch
  you are on. It is drawn dimmed: switching branches is not built yet.
- **Seven dimmed buttons**: **Undo**, **Redo**, **Pull**, **Push**, **Branch**, **Stash** and
  **Pop**. They show where those actions will be; none of them works in 0.5.1.
- **Refresh.** Reads the repository again now. You rarely need it, because gitMedussa follows
  changes by itself (see [It keeps itself up to date](#it-keeps-itself-up-to-date)).
- **Search commits.** Marks the commits that match what you type. See
  [Search and the finder](search-and-finder.md).
- **A dimmed "…" button**, where settings will go. There is no settings screen yet.

## The branches panel

The left panel lists the repository's names in four sections, **LOCAL**, **REMOTE**, **STASHES**
and **TAGS**, each with its count.

- Branch names that contain `/` are grouped into folders: `feature/login` sits in a `feature`
  folder.
- The branch you are on has a tick. When no branch is checked out, the top of **LOCAL** has a row
  **HEAD (detached at** *short hash***)**.
- **REMOTE** has one group per remote, such as `origin`.
- A local branch that follows a remote branch shows how many commits it is ahead (an up arrow
  and a number) and behind (a down arrow and a number). Its tooltip says it in words, for example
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
- **Collapse the whole panel** with the side-bar button at the right of the **Filter** row, or with
  **Cmd+B** (macOS) or **Ctrl+B** (Windows). See [Panels and layout](panels-and-layout.md).

## The status bar

From left to right: the repository's folder, the branch (or **HEAD detached at** and a short
hash), the commits loaded (**Loading commits…**, then a count such as **2400 commits loaded…**
while the history comes in, and the same without the dots when it has all arrived), and a note when there is something to say, such as
**Automatic refresh is off for this repository. Use Refresh.** The **100%** at the right end is
dimmed: zooming is not built.

## Open a repository

A repository opens in a tab of its own. Any of these opens one:

- **The welcome screen.** With no tab open, the window says
  **Open a folder that contains a Git repository.** Click **Open repository**.
- **The menu (macOS).** **File > Open Repository…**
- **The keyboard.** **Cmd+O** (macOS) or **Ctrl+O** (Windows).
- **The tab bar.** Click **+** after the last tab.
- **The finder.** Press **Cmd+P** or **Ctrl+P** and choose **Open repository…**, or choose one of
  your recent repositories (listed as **Recent ·** and its path).
- **The command line** (an option for developers). Give a folder after the program's full path;
  the installers do not put `gitmedussa` on your `PATH`. On macOS the program is
  `/Applications/gitMedussa.app/Contents/MacOS/gitmedussa`; on Windows it is
  `%LOCALAPPDATA%\Programs\gitMedussa\gitmedussa.exe`. The folder opens in addition to the tabs
  gitMedussa restores.
- **At start.** gitMedussa reopens the tabs you had open when you last quit.

When the system's folder picker opens, choose the repository's top folder (the one that holds
`.git`) or any folder inside it. Opening a repository that is already
open switches to its tab; a folder inside an open repository counts as that repository.

You cannot drag a folder onto the window to open it.

!!! note "Command-line options"
    The program also accepts `--version`, which prints `gitMedussa` and the version, and exits.
    Its other options (`--bench` and its companions) are for the project's speed measurements. An
    argument that starts with `-` is never taken as a folder: an unknown one prints an error and no
    window opens. On Windows the program has no console, so neither message is visible there.

### When a folder does not open

gitMedussa says why in the centre of the window. The headings are:

| Heading | What it means |
|---|---|
| **This folder is not a Git repository** | Choose the main folder of a repository, the one that contains a `.git` folder. |
| **Git was not found on this computer** | gitMedussa uses the Git installed on the computer and found none. See [Install](install.md#what-you-need). |
| **Git is too old** | The installed Git is older than 2.31.0. Update Git. |
| **Git does not trust this folder** | The folder belongs to another user account. The message shows the `git config --global --add safe.directory` command to run once if you trust it. |
| **This repository format is not supported yet** | The repository uses SHA-256 object names, which gitMedussa does not read. |
| **Git did not answer** | Git stopped responding. Try again, or open the folder again. |

The page has a **Retry** button and an **Open another folder** button. If only part of the history
loaded before an error, the status bar says **History is incomplete.** and the page offers
**Show the rows loaded**.

### A hint for very large histories

When a repository has at least 10,000 commits and no commit-graph file (a file Git can build to
speed up reading history), a strip above the graph says
**This repository has no commit-graph file, so its history loads slower.** It shows the command
`git commit-graph write --reachable` with a **Copy** button. gitMedussa never runs it for you: run
it yourself in the repository's folder if you want the speed. The strip can be closed.

## Read-only: nothing you do changes your repository

gitMedussa 0.5.1 is a viewer. Every Git command it runs only reads: it lists the history, reads
files and diffs, and asks Git for the status and the blame. It never commits, checks out, fetches,
pulls, pushes, merges, stashes or deletes anything. It even tells Git not to take the small
optional lock that a status check normally takes, so it does not touch the repository's index
while it reads.

The only file gitMedussa writes is its own settings file, kept outside your repositories (see
[Settings](settings.md)). Nothing you click can damage a repository, so it is safe to open any
repository and explore.

The dimmed buttons and greyed-out commands you see are the actions planned for later versions.
Writing to a repository (staging, committing, branches, fetch, pull and push) is the next
milestone on the project's [roadmap](../project/roadmap.md).

Things gitMedussa does that act outside its window: it copies text to the clipboard when you ask
(a commit hash, a file path, the commit-graph command), opens the project's web page in your
browser from the About card, and opens the system's folder picker.

## It keeps itself up to date

gitMedussa watches the repository's files and its `.git` folder. When you edit a file, commit,
switch branches or fetch in another program, the window updates by itself: the uncommitted
changes, the branches and the graph follow without a reload. The selected commit stays selected;
if it no longer exists, the checked-out commit is selected instead.

- **On macOS** it updates while any part of the window is visible.
- **On Windows** it updates only while gitMedussa is the active window, and once when you come
  back to it.
- **Refresh by hand** with the toolbar's **Refresh**, **View > Refresh** on macOS, **Cmd+R**
  (macOS), or **Ctrl+R** or **F5** (Windows).

When a repository cannot be watched (a network drive, for example), the status bar says
**Automatic refresh is off for this repository. Use Refresh.**

When Git takes more than 30 seconds without answering a command you started, gitMedussa asks
**Git is not answering. Keep waiting or stop?** with **Keep waiting** and **Stop**. Nothing is
stopped until you choose.

## See the version

The About card shows the logo, the name, the version and the build, as **Version 0.5.1** followed
by a short commit hash in brackets, and a link to the project on GitHub. Open it with
**gitMedussa > About gitMedussa** on macOS, or the finder command **About gitMedussa** on both
systems. **Escape** or a click outside the card closes it.

<!-- picture: about | the About card over the window, showing the logo, the name and the version line | alt: The About card with the gitMedussa logo, its name and its version | caption: The About card names the version and the build. -->
