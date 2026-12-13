# Keyboard shortcuts

Every key gitMedussa 0.5.1 responds to, in one place, for macOS and Windows side by side. The table is
taken from the key bindings in the application's code, so a key that is not listed here does nothing.

On macOS, the finder and the tooltips show keys as symbols: ⌘ is Cmd, ⌥ is Option, ⇧ is Shift and
⌃ is Control. On Windows they show the names, such as `Ctrl+Alt+B`.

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

**Cmd+P** and **Cmd+Shift+P** (**Ctrl+P** and **Ctrl+Shift+P**) also close the finder when it is
open, or switch it between everything and commands only. While the finder or the About card is
open, the other keys in this table do nothing.

!!! note "Ctrl+Alt+B on Windows"
    Windows sends the AltGr key as Ctrl+Alt, and on some keyboard layouts (Czech and Slovak, for
    example) AltGr+B types a character. So that typing is never taken over, **Ctrl+Alt+B** does
    nothing while the caret is in a text box: the **Search commits** box, the branches panel's
    **Filter** box or the finder. Press **Escape** to leave the box first, or click the **Details**
    strip. On macOS, **Cmd+Option+B** works everywhere. This rule has not been tried on those
    keyboards.

## In the graph

These work when the graph has the keyboard (click a row to give it the keyboard).

| What it does | macOS and Windows |
|---|---|
| Select the row above or below | **Up**, **Down** |
| Close the open diff; pressed again, clear the selection | **Escape** |

The graph has no Page Up, Page Down, Home or End keys. Scroll with the mouse wheel, the trackpad or
the scroll bar.

## In a diff

| What it does | macOS and Windows |
|---|---|
| Scroll a line | **Up**, **Down** |
| Scroll a page | **Page Up**, **Page Down** |
| Go to the start or the end | **Home**, **End** |
| Close the diff | **Escape** |

## On the file history screen

| Where | What it does | macOS and Windows |
|---|---|---|
| The list of commits | Select the commit above or below | **Up**, **Down** |
| The list of commits | Move the selection a page | **Page Up**, **Page Down** |
| The list of commits | Select the first or the last entry | **Home**, **End** |
| The list of commits | Close the history screen | **Escape** |
| The File view | Scroll a line | **Up**, **Down** |
| The File view | Scroll a page | **Page Up**, **Page Down** |
| The File view | Go to the start or the end | **Home**, **End** |

## In the finder and the command palette

| What it does | macOS and Windows |
|---|---|
| Move the selection (going round at the ends) | **Up**, **Down** |
| Move the selection a page | **Page Up**, **Page Down** |
| Run the selected entry | **Enter** |
| Close the finder | **Escape** |

## In the right-click menu of a file

| What it does | macOS and Windows |
|---|---|
| Move between the items | **Up**, **Down** |
| Choose the item | **Enter** |
| Close the menu | **Escape** |

The menu opens only with a right-click: no key opens it.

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
| Click the selected row of the graph | Clears the selection |
| Right-click a file in the details panel | Opens the menu with **File history**, **File blame** and **Copy file path** |
| Double-click a divider | Puts it back to its default size ([Panels and layout](panels-and-layout.md)) |
| Click a **Branches** or **Details** strip | Opens that panel |
