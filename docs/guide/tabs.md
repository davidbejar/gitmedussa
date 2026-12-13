# Repository tabs

This page explains how to keep several repositories open at once and move between them. It also
says what gitMedussa does with the tabs you are not looking at, and which tabs come back at the next
start.

## Open several repositories

Each repository opens in a tab of its own, after the last one. Open another with **+** at the end
of the tab bar, **Cmd+O** (macOS) or **Ctrl+O** (Windows), or any other way in
[A tour of the window](tour.md#open-a-repository).

Opening a repository that is already open switches to its tab instead of opening it twice. A folder
inside an open repository counts as that repository, unless it is a repository of its own.

## Move between tabs

| To | Do this |
|---|---|
| Show a tab | Click it |
| Show tab 1 to 9 | **Cmd+1** to **Cmd+9** (macOS), **Ctrl+1** to **Ctrl+9** (Windows). **9** is the ninth tab, not the last. |
| Show the next tab | **Ctrl+Tab** on both systems. After the last tab it goes back to the first. |
| Show the previous tab | **Ctrl+Shift+Tab** on both systems |
| Use the menu (macOS) | **View > Next Tab**, **View > Previous Tab** |
| Use gitMedussa's finder (the box over the window for branches, files, repositories and commands) | **Cmd+P** (macOS) or **Ctrl+P** (Windows), then a repository listed as **Open tab ·** and its path |

<!-- picture: tab-bar | the tab bar with three repository tabs, the pointer over one of them showing its full path in a tooltip, and the + after the last tab | alt: The tab bar with three repository tabs and a tooltip showing one tab's full path | caption: One tab for each repository; hover over a tab for its path. -->

The tab shows the repository's folder name; hover over it for the whole path. Two repositories with
the same folder name are not told apart on the tab itself yet.

Tabs are up to 240 points wide and shrink to 100 points when there are many. Past that, the row of
tabs scrolls sideways with the mouse wheel or the trackpad (there is no scroll bar), and the tab
shown is always scrolled into view.

## What a tab in the background does

A tab you are not looking at stays loaded, so switching back to it needs no reload: its graph, its
selection and its scroll position are where you left them.

gitMedussa keeps watching the folder of a background tab but holds the refresh until you show the
tab again. It then brings the tab up to date, and it reopens the repository if the folder was moved
or deleted in the meantime.

The details panel follows the selection of the tab shown, so opening or closing it by hand in one
tab is not carried to the next.

Each open tab keeps its history in memory. The project's measured memory figure is for one
repository open; see [Performance](../performance/overview.md).

## Close a tab

- Click the **×** on the tab.
- Middle-click the tab.
- Press **Cmd+W** (macOS) or **Ctrl+W** (Windows), or use **File > Close Tab** on macOS.
- Choose **Close tab** in the finder.

The tab to the right takes its place, or the one to the left when it was the last. Closing the last
tab shows the welcome screen.

## Tabs at the next start

When you quit, gitMedussa remembers the open tabs and which one was shown, and opens them again at
the next start.

- Only the tab that was shown loads at start. The others show their name and load the first time
  you select them, so the start does not wait for them.
- A tab whose folder is gone, or is no longer a Git repository, stays as a tab and says what is
  wrong when you select it, with **Retry** and **Open another folder**. Close the tab if you no
  longer need it.
- A folder given on the command line opens in addition to the restored tabs.

The settings file keeps at most 100 tabs.

## Recent repositories

gitMedussa also remembers the ten repositories you opened or showed most recently. Open tabs count
toward the ten: with eight tabs open, only two closed repositories are remembered. The closed ones
are in the finder (**Cmd+P** or **Ctrl+P**), listed as **Recent ·** and their path;
choosing one opens it in a new tab. A recent repository that is open is listed once, as an open
tab. The welcome screen does not list them.
