# Settings

This page lists what gitMedussa remembers between launches and where it keeps it. There is no
settings screen in gitMedussa 0.5.1: every choice is made in the window itself and remembered for
you.

## What gitMedussa remembers

The greyed-out **…** button at the right of the toolbar is where a settings screen will go. Until
then, these choices are remembered as you make them:

| What | Where you change it |
|---|---|
| The open tabs and which one is shown | The tab bar ([Repository tabs](tabs.md)) |
| The ten most recent repositories | Opening or showing a repository |
| The diff layout (**Unified**, **Split**, **Inline**) | The diff's option bar, or the command palette: gitMedussa's finder (the box over the window for branches, files, repositories and commands) showing commands only, opened with **Cmd+Shift+P** (macOS) or **Ctrl+Shift+P** (Windows) |
| **Word diff** and **Ignore whitespace** | The diff's option bar, or the command palette |
| **Hunks** or **Whole file** | The diff's option bar |
| **Path** or **Tree**, separately for a commit's files, the uncommitted changes and a stash's files | The switch above each list |
| The widths of the side panels, the graph's columns, the one-column graph beside a diff, the file history's list and the blame gutter | Dragging an edge ([Panels and layout](panels-and-layout.md)) |
| Whether the branches panel is collapsed | **Cmd+B** or **Ctrl+B**, or its button |
| Which sections and folders of the branches panel are folded, for each repository | Clicking them |

These are kept once for the whole application, not per repository, except the folds of the
branches panel.

Not remembered: whether the details panel is open (it follows the selection), the text in the
search and filter boxes, which branches are hidden in the graph
([Hide and solo branches](hide-and-solo.md)), and the blame switches **Detect moved lines** and **Detect copied lines**,
which are off at every start.

## The settings file

Everything above is kept in one small text file:

| System | File |
|---|---|
| macOS | `~/Library/Application Support/gitMedussa/settings.txt` |
| Windows | `%APPDATA%\gitMedussa\settings.txt` |

gitMedussa writes the file shortly after a change and when you quit. It writes nothing inside your
repositories, and it keeps no other files: no log file and no cache on disk.

You do not need to open the file. If you want to:

- **Read it**: it is plain text, one `key = value` per line, and it holds the paths of the
  repositories you opened.
- **Edit it** only while gitMedussa is closed: the program writes it again while it runs.
- **Delete it** to start fresh: it is safe. Quit gitMedussa first. At the next start you get the
  default layout and no tabs, and a new file is written.

If gitMedussa cannot read the file at start (it is damaged, or is not gitMedussa's), it does not
delete it. It renames it `settings.txt.unreadable-` followed by the date and time, in the same
folder, starts with the defaults, and says so in a strip above the centre of the window. It keeps
the five newest of these backups. You can open a backup in a text editor and copy back what you
need, or delete it.

## Choose the Git program

There is no setting for which Git gitMedussa uses. It finds Git by itself, as
[When Git is not found](install.md#when-git-is-not-found) explains.

## Reference

- The environment variable `GITMEDUSSA_SETTINGS_DIR`, when it is set, names another folder for the
  settings file. It is meant for developers.
- Every key and the file's exact rules are in the reference page
  [The settings file](../development/settings-file.md).
