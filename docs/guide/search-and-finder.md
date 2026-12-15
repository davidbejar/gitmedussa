# Search and the finder

This page shows how to find a commit in the graph, and how to jump to a branch, a file, a
repository or a command from the keyboard. Two tools do this: the **Search commits** box, which
marks commits in the graph, and gitMedussa's finder, one box over the window for everything else
(not to be confused with the macOS Finder).

## Find a commit

<!-- picture: replace search.png: the same search at the 0.6.0 defaults (panels of 210 and 330 points, divider lines between the columns) -->
<figure markdown="span">
  ![The Search commits box with the query "wind", the counter 2/145 and two arrows, the matching commits highlighted in the graph with the second match selected and its details open on the right](../assets/screens/search.png)
  <figcaption>Search marks the matching commits and keeps the rest of the graph in view.</figcaption>
</figure>

1. Click the **Search commits** box at the right of the toolbar, or press **Cmd+F** (macOS) or
   **Ctrl+F** (Windows). On macOS the menu item is **View > Search Commits**.
2. Type part of a commit message, an author, or the start of a commit hash.
3. Press **Enter** to go to the next match and **Shift+Enter** for the previous one, or click the
   arrows that appear in the box once there are matches. Each step selects the matching commit,
   so its details show on the right.
4. Press **Escape** to clear the box. Press it again on the empty box to give the keyboard back to
   the graph.

Each tab keeps its own search: switching tabs shows that tab's text and matches. When you click
into the box, its text is selected, so typing replaces it. With no repository open, the box is
greyed out.

The graph is not filtered: matching rows are highlighted, the others are dimmed, and every row stays
where it was. While branches are hidden, the search looks only at the commits the graph shows
([Hide and solo branches](hide-and-solo.md#search-and-hidden-branches)).

### What a search looks at

| It matches | How |
|---|---|
| The first line of the commit message | Any part of it, ignoring case |
| The author's name or email address | Any part of it, ignoring case |
| The commit hash | When the text is 4 to 40 hexadecimal digits, commits whose hash starts with it |

The rest of the message (the body) is not searched. Spaces at the start and end of the text are
dropped; spaces inside it count. The text is cut at 256 characters.

Case is ignored only in the basic way: accented letters must be typed as they are written (`e`
does not find `é`), and special cases such as `ß` and `SS` do not match each other. (The finder is
more forgiving; see below.)

### The count

The count next to the box says how the search stands:

- **1 match** or **12 matches** while no match is selected;
- **3 of 12** once you step to a match;
- **3/12** (or **0/12**) when the window is narrow;
- **No matches** when the whole history has been searched and nothing matches.

### On a very large history

The search runs in small slices between frames, so the window goes on taking your typing and
scrolling while it searches. While the history is still loading, the matches grow as rows arrive, and the count appears as soon as there
is something to say.

!!! note
    Putting the caret in **Search commits** while a [file history](file-history-and-blame.md) is
    open closes the file history and returns to the graph.

## Jump with the finder

<figure markdown="span">
  ![The finder box over the window with the query "mode", listing under BRANCHES a local branch, a remote branch and two stashes](../assets/screens/finder.png)
  <figcaption>The finder: type a few letters to reach a branch or a stash; the same box also finds files, repositories and commands.</figcaption>
</figure>

gitMedussa's finder is a box over the window that lists what you can jump to, filtered as you
type.

1. Press **Cmd+P** (macOS) or **Ctrl+P** (Windows). The box says
   **Branch, command, file or repository**.
2. Type a few letters. The letters must appear in order, not next to each other, so `fbar` finds
   `feature/bar`.
3. Move with **Up** and **Down** (they go round from the last entry to the first), or **Page Up**
   and **Page Down**, then press **Enter**, or click an entry.
4. **Escape** closes the finder without doing anything. So does pressing **Cmd+P** or **Ctrl+P**
   again, or a click outside the box.

While the finder is open, the window's other shortcuts (such as **Cmd+O** or **Ctrl+B**) do
nothing, except **Cmd+Q**, which still quits on macOS.

The results come in four groups. Each group shows at most 100 entries; its title still counts
every match.

| Group | What it lists | What **Enter** does |
|---|---|---|
| **BRANCHES** | Local branches (**Local branch**, or **Checked-out branch**), remote branches (**Remote branch**), tags (**Tag**), stashes (**Stash**) and a detached `HEAD` (**Detached HEAD**) | Scrolls the graph to its commit and selects it. For a commit that only hidden branches reach, it asks first ([Hide and solo branches](hide-and-solo.md#when-you-jump-to-a-hidden-commit)) |
| **COMMANDS** | Everything the window can do, listed below | Runs the command |
| **FILES** | The changed files of what is selected now: a commit, a stash, or the staged, unstaged and untracked files of the uncommitted changes. At most 5,000. The second line says the change (**Modified**) or the list (**Staged**) | Opens that file's diff |
| **REPOSITORIES** | The open tabs (**Open tab · path**) and the recent repositories (**Recent · path**), with your home folder written as `~` | Switches to the tab, or opens the recent repository in a new tab |

Some rules of the matching:

- Lower-case letters match either case; a capital letter matches only a capital.
- `e` finds `é`, but `é` does not find `e`.
- Several words are matched one by one, so `open repo` finds **Open repository…**.
- A repository is matched by its folder name, not its whole path.

The finder does not find commits by their message: use **Search commits** for that. It lists only
the files that changed in the selection, not every file of the repository. Typing in it runs no
Git command and reads nothing from the disk.

When nothing matches, the box says **Nothing matches** followed by your text.

## Run a command from the keyboard

<figure markdown="span">
  ![The command palette with an empty query, listing commands with their descriptions and keys, such as Open repository, Refresh and Search commits](../assets/screens/command-palette.png)
  <figcaption>The command palette lists every command with its description and its key. The commands that would change a repository are greyed out further down.</figcaption>
</figure>

Press **Cmd+Shift+P** (macOS) or **Ctrl+Shift+P** (Windows) to open the command palette: the
finder showing commands only. The box says **Command**. Press the same key again to close it, or
**Cmd+P** or **Ctrl+P** to switch to the full finder, which lists the same commands under
**COMMANDS**.

### Commands that run

Some names change with the state: the palette says **Hide branches panel** while the panel is
open and **Show branches panel** while it is closed, and so on. The current diff layout and file
layout are marked.

Commands with a key:

| Command | What it does | macOS | Windows | Available when |
|---|---|---|---|---|
| **Open repository…** | Choose a folder with a Git repository | **Cmd+O** | **Ctrl+O** | Always |
| **Refresh** | Read the repository again | **Cmd+R** | **Ctrl+R** (also **F5**) | A repository is shown |
| **Search commits** | Put the caret in the **Search commits** box in the toolbar | **Cmd+F** | **Ctrl+F** | A graph is shown |
| **Close tab** | Close the repository shown | **Cmd+W** | **Ctrl+W** | A tab is open |
| **Next tab** | Show the tab to the right | **Ctrl+Tab** | **Ctrl+Tab** | Two tabs or more are open |
| **Previous tab** | Show the tab to the left | **Ctrl+Shift+Tab** | **Ctrl+Shift+Tab** | Two tabs or more are open |
| **Hide branches panel** / **Show branches panel** | Branches, remotes, stashes and tags, at the left of the window | **Cmd+B** | **Ctrl+B** | Always |
| **Hide details panel** / **Show details panel** | The panel at the right of the window | **Cmd+Option+B** | **Ctrl+Alt+B** | A tab is open |
| **Quit gitMedussa** | Close the window and stop the program | **Cmd+Q** | no key | Always |

Commands without a key:

| Command | What it does | Available when |
|---|---|---|
| **Diff layout: unified** | Old and new lines in one column | Always |
| **Diff layout: split** | Old and new side by side | Always |
| **Diff layout: inline** | Changed lines merged into one row | Always |
| **Turn word diff on** / **Turn word diff off** | Mark the changes inside a line | Always |
| **Ignore whitespace in diffs** / **Stop ignoring whitespace in diffs** | Compare lines without their whitespace | Always |
| **Show changed files as a path list** | One row for each file | Always |
| **Show changed files as a tree** | A row for each folder, then its files | Always |
| **Copy the commit hash** | The full hash of the selected commit | One commit is selected (not several, a stash or the uncommitted changes) |
| **Show all branches** | Bring back the branches hidden in the graph ([Hide and solo branches](hide-and-solo.md)) | Some branches are hidden; otherwise it is listed last, greyed out |
| **About gitMedussa** | The version of the program and its web page | Always |

The diff and file-layout commands work even with no repository open: they set the choice for the
whole application, and it is remembered.

### Commands that are greyed out

These twelve commands are listed, greyed out, and cannot run. They would change a repository, and
gitMedussa 0.6.0 only reads repositories. They show what is planned; see
[What is not there yet](limits.md).

| Command | What it will do |
|---|---|
| **Undo** | Undo the last action |
| **Redo** | Redo what was undone |
| **Stage all changes** | Put every changed file in the next commit |
| **Unstage all changes** | Take every file out of the next commit |
| **Discard all changes** | Revert every changed file |
| **Stash changes** | Put the changes aside |
| **Pop stash** | Bring back the latest stash |
| **Create branch** | Start a branch at the selected commit |
| **Fetch all remotes** | Read new commits from every remote |
| **Pull** | Fetch and merge the branch it follows |
| **Push** | Send the branch to its remote |
| **Open in external diff tool** | Compare the file with the last commit |

## Filter the branches panel

The **Filter** box at the top of the branches panel narrows the panel itself. It keeps every
branch, remote branch, stash and tag whose full name contains your text, ignoring case. Folders
that hold a match open by themselves, a section with no match says **No matches**, and the counts
next to the section names keep showing the totals. See [A tour of the window](tour.md#the-branches-panel).
