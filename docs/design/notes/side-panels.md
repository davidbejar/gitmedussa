# Fix round 0.5.1 (package 4): the side panels, as built

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the side panels: collapse, strips, glyph and keys (fix round 0.5.1, package 4). Records this note serves: [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](../../decisions/design/0122-collapsible-side-panels.md), [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](../../decisions/design/0123-panel-shortcuts.md), [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](../../decisions/design/0119-draggable-dividers.md), [DES-0128: Open: should a details panel closed or opened by hand stay so across selection changes and restarts?](../../decisions/design/0128-open-manual-details-choice-persists.md), [DES-0133: Open: should dividers stay invisible at rest, or show an always-visible line?](../../decisions/design/0133-open-divider-look.md), [DES-0135: Open: where should Ctrl+Alt+B work on Windows?](../../decisions/design/0135-open-ctrl-alt-b-on-windows.md), [DES-0136: Open: should the left panel's collapse control stay in the filter row?](../../decisions/design/0136-open-left-panel-control-place.md), [DES-0134: Open: should the graph choose its layout from the room it really has when the left panel is collapsed?](../../decisions/design/0134-open-layout-with-left-panel-collapsed.md).

What the maintainer decided on 2026-12-12 (question dialog): the right panel's edge is draggable
like the left one's; each side panel collapses to a thin strip with its name ("Details", and
"Branches" for the left panel); the arrow on the strip is replaced by our own drawing of a
window with a side bar; Cmd+B (Ctrl+B) toggles the left panel and Cmd+Alt+B (Ctrl+Alt+B) the right
one, both also commands of the finder. The sizes and the collapsed state are saved, one set for
all tabs. Everything below that is not in that list is a working choice of the package's author or
of the orchestrator (none was asked, each can be changed).

## What the user sees.

- Dividers can be found. The 6 point strip stays invisible at rest. Under the pointer a line of
  2 points shows in the middle of it, in the accent colour at 60 %; while the divider is dragged
  the line is the accent, solid, wherever the pointer is. This is the orchestrator's rule for
  every divider; the graph's own edges use the same two colours (`hover_line()`, `held_line()`,
  `LINE_WIDTH`).
- The right panel's edge is the shared divider: same numbers as before (380 default, 280 minimum,
  640 maximum, the centre keeps 360), a double-click puts it back, one save at the end of a drag
  and none while it moves (the old code saved on every move), the window shows less in a small
  window and keeps the saved width.
- The left panel collapses to a strip 28 points wide, the width of the right panel's, with the
  glyph at the top and "Branches" written down it, one letter under the other. A click anywhere
  on the strip opens the panel. The left panel's own edge is not drawn while it is collapsed, and
  the centre takes the room. A collapsed strip never gives way in a small window: only the open
  panels do, the right one first.
- The control that collapses a panel is the glyph, in the panel's header: for the right panel
  where the arrow was; for the left panel at the right end of the filter box's row, which gave up
  36 points of its width for it. Tooltips: "Hide branches" and "Show branches", "Hide details" and
  "Show details", each followed by the shortcut in brackets (on macOS the symbols, as `Hide
  details (⌥⌘B)`; on Windows `Hide details (Ctrl+Alt+B)`).
- The glyph is our own drawing on the toolbar icons' mechanism (stroked paths on a 24 by 24
  grid): a rounded rectangle and a vertical bar near the left edge for the left panel, near the
  right edge for the right panel (the mirror image).
- The finder lists "Hide branches panel" or "Show branches panel", and "Hide details panel" or
  "Show details panel" (the second existed; both now show their key). The View menu has "Toggle
  Branches Panel" and "Toggle Details Panel".

## Working choices.

- What is saved. The left panel's collapsed state is saved (`layout.left_collapsed`, written only
  when on) and restored at start, one for all tabs; a settings file of 0.5.0 has no such key and
  starts with the panel open. Nothing is saved for the right panel's collapse (the orchestrator
  suggested `panel.details_collapsed`): its state follows the selection, and a choice by hand
  holds only until the selection changes (`shell/collapse.rs`). At a restart nothing is selected,
  so the panel is collapsed whatever was saved; a saved choice could only matter by keeping the
  panel closed when a commit is selected, which would change the rule. The rule was kept and the
  existing key is carried through unchanged.

  **Open question for the maintainer** (not decided): should a details panel the user closed by
  hand stay closed (and one opened by hand stay open) across selection changes, and across
  restarts? Today's rule (2026-12-10) ends the manual choice at the next selection change, so
  nothing is saved for the right panel.
- While the left panel is collapsed its content is not built: no list, no filter box, no
  scrollbar. The panel's entity stays, so the filter text, the scroll position and the folds are
  there when it opens. Refs that change while the panel is away (a checkout, a new branch) are
  not built while it is away; they are read at the moment it opens, before its first frame, so
  that no frame shows the old tick or a missing row. The ahead and behind step still starts only
  after a frame that draws the panel.
- Keyboard focus. If the filter box had the keyboard when the left panel collapses (by key,
  click or finder), the keyboard goes to the page's graph, diff or history, at the next frame.
  If something else had it (the search box), it stays there.
- The graph's layout (the wide or the compact form) follows the centre both panels would leave
  when open, as it did for the right panel, so collapsing the left panel gives the message column
  more room and switches no layout.
- The keys. Cmd+B (Ctrl+B) works everywhere in the window, in a text box too (it types nothing).
  Cmd+Alt+B works everywhere on macOS. On Windows Ctrl+Alt+B is bound outside text boxes only
  (`!TextInput`), because Ctrl+Alt is how AltGr arrives and AltGr+B types a character on some
  keyboards (Czech and Slovak); not tried on those keyboards. Toggling the right panel with
  nothing selected does what a click on its strip or its arrow does: it opens by hand, and the
  next toggle closes it. Neither key moves the keyboard (the right panel has nothing that takes
  it). The keys work with the graph, a diff or the file history on the screen, and do nothing
  behind the finder, as the window's other keys.
- No clash. Every key the product binds, on both systems: Cmd+O, W, F, R, Q, P, Shift+P, 1 to 9
  and the text box's Cmd+A, C, X, V, Left, Right on macOS; Ctrl+O, W, F, R, P, Shift+P, 1 to 9,
  F5 and Ctrl+A, C, X, V on Windows; Ctrl+Tab and Ctrl+Shift+Tab on both; plain keys (arrows,
  Home, End, Page keys, Enter, Escape, Backspace, Delete) in the contexts of the graph, the diff,
  the history, the file view, the menus and the text box. None is B. A test asks the key map of
  the host and finds exactly one binding for each of the two keys; the other system is checked
  against the written list.
- The finder's "details" command keeps its rule (it needs a tab open); the branches command works
  with none, as the keys do.

**Not seen by eye.** The look of the hover and held lines, the glyph, the strips, the tooltips;
that the divider is easy to find; the keys on a real keyboard and on Windows. All is tested on the
headless test platform only.
