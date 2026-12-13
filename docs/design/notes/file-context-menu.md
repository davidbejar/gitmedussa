# The right-click menu on a file as built (iteration 5, package 8)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the right-click menu on a file (iteration 5, package 8). Records this note serves: [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](../../decisions/design/0099-history-ways-in.md), [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](../../decisions/design/0107-history-first-view.md), [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](../../decisions/design/0124-blame-from-uncommitted-opens-uncommitted-row.md). Where it says "the table above", it means the decisions of the iteration 5 interview (2026-12-11).

What was built against the "Ways in" and "Which view opens first" rows above and the mockup
[Menus.dc.html](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Menus.dc.html). The first part is decided; the second part is the working
choices of the package's author, none of which was asked of the maintainer, and each can be changed.

**Decided** (the table above, maintainer's decision of 2026-12-11):

- A right-click on a changed file opens a small menu with exactly three items, in this order:
  "File history", "File blame" and "Copy file path". There are no other items.
- "File history" opens the file's history in Diff view, from the commit the row belongs to, with
  blame off. "File blame" opens it in File view with "Show blame" switched on: the text is shown
  first, then the blame is read, with "Detect moved lines" and "Detect copied lines" off. Neither
  is saved: a screen opened later with "File history", the History button or the row icon starts
  on Diff view with blame off.
- "Copy file path" puts the path on the clipboard.

## Where the menu opens.

- On the files of a commit, in the details panel on the right.
- On the files of a stash, in the same panel.
- On the rows of the uncommitted-changes lists (staged, unstaged and untracked), in the Path and in
  the Tree layout. Folder rows and the "N more" rows have no menu.
- It also opens while a file history is on screen, because the right panel stays on screen and
  usable. A choice then replaces the open history, as a left click on those rows does.
- It opens at the pointer and flips to the other side of the pointer at the right and bottom edges
  of the window. The row it is about is marked while it is open; the selection and the open diff
  do not change.
- It closes on Escape, on a click outside it, on the wheel, on choosing an item, and when the window
  loses the keyboard. Up and down move over the items that can be chosen, and Enter chooses. A
  right-click on another row moves the menu there. There is one menu at a time, and it belongs to
  the tab.

**The rule for the uncommitted rows** (a working file has no commit of its own):

- History and blame start at the commit `HEAD` names, and ask under the name `HEAD` knows the file
  by. It is the one rule of the History button and the row icon (`history_path`).
- Both items are off when `HEAD` does not have the file: an untracked file, a file new to the index
  (also when it was edited afterwards: "AM"), and a conflict where our side lacks it. They are also
  off before the first commit.
- A renamed file asks under its old name, also when it was edited after the rename ("RM", whose
  unstaged row takes the name from its staged twin). Blame is also off for a submodule.
- "Copy file path" always copies the path the row has now (the new name of a rename), whatever the
  other two items do.

**Working choices of the package's author** (not asked, not decisions):

- Conflicts: "added by us" (AU), "both added" (AA) and "deleted by them" (UD) have the file at
  `HEAD`, so the items are on. "Deleted by us" (DU), "added by them" (UA) and "both deleted" (DD)
  do not, so the items are off.
- A staged copy asks the history of the file it was copied from, as a rename asks the old name.
- A file of a commit: history is always on. Blame is off for a file the commit deleted and for a
  submodule.
- A file of a stash: history and blame are off, because a stash file has no history of its own.
  Only "Copy file path" works.
- "Copy file path" copies the path relative to the top of the work tree, with forward slashes, as
  Git shows it, and for a rename the new path. A name that is not valid text (not UTF-8) cannot be
  copied faithfully, so that item is off. A name with quotes, spaces or letters outside ASCII is
  copied as it is, not quoted as Git would quote it.
- An item that cannot work is shown dim, cannot be highlighted or chosen, and the keys skip it.
  Nothing is highlighted when the menu opens. The pointer highlights the item under it.
- A separator line sits between "File blame" and "Copy file path", as in the mockup. The keys and
  the pointer pass over it.
- Differences from the mockup: no icons on the items, and no "⌥⌘C" hint on "Copy file path",
  because no such shortcut exists. The text inset is the mockup's without the icon column.
- There is no keyboard way to open the menu. The mouse opens it. Ctrl-click on a Mac opens it too,
  because the toolkit turns it into a right press (read in its source, not tried).
- The menu closes when the tab is switched or closed, and when the page is loaded again. It is not
  kept for when the user comes back. Opening the finder or the About dialog closes it.
- The row the menu is about is shown as the mockup shows a menu's target row: the accent colour at
  0.14 as a fill, inside a 1 px ring of the accent at 0.7.
- A left or middle click outside the menu only closes it (it does not also press what is under
  it). A right click outside closes it and opens the menu on the row under the pointer.
- The look of the menu itself (colours, shadow, radius, sizes) is built from the mockup and has not
  been looked at on a screen.
