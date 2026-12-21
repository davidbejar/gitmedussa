# Keyboard shortcuts

This page lists every key binding of gitMedussa 0.6.1, for macOS and Windows side by side. A key
that is not listed here does nothing.

On macOS, gitMedussa's finder (the box over the window that **Cmd+P** opens; not the macOS Finder)
and the tooltips show keys as symbols: ⌘ is Cmd, ⌥ is Option, ⇧ is
Shift and ⌃ is Ctrl. On Windows they show the names, such as `Ctrl+Alt+B`.

## Anywhere in the window

| What it does | macOS | Windows |
|---|---|---|
| Open a repository (folder picker) | **Cmd+O** | **Ctrl+O** |
| Close the tab shown | **Cmd+W** | **Ctrl+W** |
| Show the next tab (goes round) | **Ctrl+Tab** | **Ctrl+Tab** |
| Show the previous tab (goes round) | **Ctrl+Shift+Tab** | **Ctrl+Shift+Tab** |
| Show tab 1 to 9 | **Cmd+1** to **Cmd+9** | **Ctrl+1** to **Ctrl+9** |
| Refresh the repository now | **Cmd+R** | **Ctrl+R** or **F5** |
| Show or hide the branches panel (left) | **Cmd+B** | **Ctrl+B** |
| Show or hide the details panel (right) | **Cmd+Option+B** | **Ctrl+Alt+B** (not inside a text box, see below) |
| Put the caret in **Search commits** | **Cmd+F** | **Ctrl+F** |
| Open the finder | **Cmd+P** | **Ctrl+P** |
| Open the command palette (the finder with commands only) | **Cmd+Shift+P** | **Ctrl+Shift+P** |
| Quit | **Cmd+Q** | no key: use the finder command **Quit gitMedussa** |

**Cmd+9** and **Ctrl+9** show the ninth tab, not the last one.

While the finder is open, **Cmd+P** and **Cmd+Shift+P** (**Ctrl+P** and **Ctrl+Shift+P** on
Windows) close it or switch it between everything and commands only. While the finder or the About
card is open, the other keys in this table do nothing, except **Cmd+Q**, which still quits.

!!! note "Ctrl+Alt+B on Windows"
    Windows sends the AltGr key as Ctrl+Alt, and on some keyboard layouts (Czech and Slovak, for
    example) AltGr+B types a character. So that typing is never taken over, **Ctrl+Alt+B** does
    nothing while the caret is in a text box: the **Search commits** box, the branches panel's
    **Filter** box or the finder. Press **Escape** to leave the box first, or click the **Details**
    strip. On macOS, **Cmd+Option+B** works everywhere. This rule has not been tried on those
    keyboards.

## In the graph

These work when the graph has the keyboard (click a row to give it the keyboard). With branches
hidden they move over the rows shown.

| What it does | macOS | Windows |
|---|---|---|
| Select the row below (older) | **Down**, **J** | **Down**, **J** |
| Select the row above (newer) | **Up**, **K** | **Up**, **K** |
| Select the first row (the top one) | **Home**, **Cmd+Up** | **Home**, **Ctrl+Home** |
| Select the last row (the bottom one) | **End**, **Cmd+Down** | **End**, **Ctrl+End** |
| Move the selection a page (the rows in view, less one) | **Page Up**, **Page Down** | **Page Up**, **Page Down** |
| Close the open diff; pressed again, clear the selection | **Escape** | **Escape** |

From several selected commits, a move goes on from the row last clicked and selects one commit.
When the **Search commits** box or the finder has the keyboard, the letters **J** and **K** are
typed there and move nothing.

## In a file list

The list of changed files of a commit, of a comparison of several commits, of a stash and of the
uncommitted changes. A click on a file gives its list the keyboard; the list keeps it after it
opens the file's diff. A click on a folder row or on blank space in the panel gives the keyboard
back to the graph or the open diff.

| What it does | macOS and Windows |
|---|---|
| Mark the next or the previous file | **Down**, **J** and **Up**, **K** |
| Open the marked file's diff | **Enter** |
| With a diff open, show the diff of the file marked | (the same **Up**, **Down**, **J**, **K**) |
| Give the keyboard to the open diff | **Right**, **Tab** |
| Go back to the graph; the diff stays open | **Left** |
| Close the open diff and go back to the graph | **Escape** |

Folder rows of the tree are skipped. In the diff, **Left** gives the keyboard back to the file
list.

## In a diff

These keys work when the diff has the keyboard: after **Right** or **Tab** in the file list, or a
click in the diff. Right after a click on a file the list still has the keyboard, and **Up** and
**Down** move to another file instead of scrolling. **Page Up**, **Page Down**, **Home** and
**End** scroll the open diff from the list too, as they do in the diff, and the list keeps the
keyboard; with no diff open they do nothing there.

| What it does | macOS and Windows |
|---|---|
| Scroll a line | **Up**, **Down** |
| Scroll a page | **Page Up**, **Page Down** |
| Go to the start or the end | **Home**, **End** |
| Give the keyboard back to the file list | **Left** |
| Close the diff | **Escape** |

## On the file history screen

In the list of commits:

| What it does | macOS and Windows |
|---|---|
| Select the commit above or below | **Up**, **Down** |
| Move the selection a page | **Page Up**, **Page Down** |
| Select the first or the last entry | **Home**, **End** |
| Close the file history | **Escape** |

In the File view and in the Diff view (when it has the keyboard):

| What it does | macOS and Windows |
|---|---|
| Scroll a line | **Up**, **Down** |
| Scroll a page | **Page Up**, **Page Down** |
| Go to the start or the end | **Home**, **End** |
| Close the file history | **Escape** |

## In the finder and the command palette

| What it does | macOS and Windows |
|---|---|
| Move the selection (going round at the ends) | **Up**, **Down** |
| Move the selection a page | **Page Up**, **Page Down** |
| Run the selected entry | **Enter** |
| Close the finder | **Escape** |

## In a right-click menu

The same keys work in the menu of a file, the menu of a branch and the menu of a commit.

| What it does | macOS and Windows |
|---|---|
| Move between the items | **Up**, **Down** |
| Choose the item | **Enter** |
| Open the small menu of a line that has one (the menu of a commit with five branches or more) | **Right**, **Enter** |
| Close the small menu | **Left**, **Escape** |
| Close the menu | **Escape** |

A menu opens only with a right-click: no key opens it.

## In the hidden-commit dialog

**Escape** closes it and keeps the branches hidden, as **Keep hidden** does
([Hide and solo branches](hide-and-solo.md#when-you-jump-to-a-hidden-commit)).

## In a text box

The text boxes are **Search commits**, the branches panel's **Filter** and the finder's box.

| What it does | macOS | Windows |
|---|---|---|
| Move the caret | **Left**, **Right** | **Left**, **Right** |
| Go to the start or the end | **Home**, **End**, **Cmd+Left**, **Cmd+Right** | **Home**, **End** |
| Select while moving | **Shift+Left**, **Shift+Right**, **Shift+Home**, **Shift+End** | the same |
| Delete | **Backspace**, **Delete** | **Backspace**, **Delete** |
| Select all, copy, cut, paste | **Cmd+A**, **Cmd+C**, **Cmd+X**, **Cmd+V** | **Ctrl+A**, **Ctrl+C**, **Ctrl+X**, **Ctrl+V** |
| Clear the text; pressed again on an empty box, leave the box | **Escape** | **Escape** |
| Go to the next or the previous match (**Search commits** only) | **Enter**, **Shift+Enter** | **Enter**, **Shift+Enter** |

In the finder, **Escape** closes the finder at once, whatever is typed.

## In the About card

**Escape** closes it.

## Mouse actions worth knowing

| Action | What it does |
|---|---|
| Middle-click a tab | Closes the tab |
| Click the selected row of the graph | Clears the selection; with a diff open, closes the diff first and keeps the row selected. A double-click does this once |
| Cmd-click (macOS) or Ctrl-click (Windows) a row of the graph | Adds the commit to the selection, or takes it out; two or more are compared ([The commit graph](graph.md#select-several-commits-and-compare-them)) |
| Shift-click a row of the graph | Selects every commit from the selected one to it |
| Right-click a branch in the branches panel, or a branch label in the graph | Opens the menu with **Hide** (or **Show**), **Solo** and **Show all** ([Hide and solo branches](hide-and-solo.md)) |
| Right-click a commit's row in the graph, or a tag label | Opens the menu with **Hide** (or **Show**) and **Solo** for each branch at that commit, and **Show all** ([Right-click a commit](hide-and-solo.md#right-click-a-commit)) |
| Click the eye at the right of a branch row in the branches panel | Hides the branch in the graph, or shows it again |
| Right-click a file in the details panel | Opens the menu with **File history**, **File blame** and **Copy file path** |
| Double-click a divider | Puts it back to its default size; between two of the graph's columns, the column on its left ([Panels and layout](panels-and-layout.md)) |
| Drag the right edge of the one-column graph beside a diff | Opens a labels column on the left of the lanes ([The commit graph](graph.md#the-one-column-graph-beside-a-diff)) |
| Rest the pointer on a commit's circle in the graph for half a second | A tooltip with **Author:** and, when the message names them, **Co-authors:**. Not on a merge dot or a stash ([The commit graph](graph.md#lines-lanes-and-colours)) |
| Rest the pointer on a **+N** chip in the graph for half a second | A tooltip with every label of the commit ([The commit graph](graph.md#branch-and-tag-labels)) |
| Click a **Branches** or **Details** strip | Opens that panel |
