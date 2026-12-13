# The right-click menu on a file

How the right-click menu on a file is built: the menu component, its ownership, and how "File blame" opens (iteration 5, package 8). An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0108](../../decisions/adr/0108-read-a-files-history-with-git-log-follow.md). Moved whole from "Iteration 5 (package 8): the right-click menu on a file" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

What the user sees, the rules and the working choices are in the
[design note](../../design/notes/file-context-menu.md) and the [design records](../../decisions/design/index.md).
The choices below are the package author's working choices unless a decision is named.

**Modules** (`crates/gitmedussa/src/`).

- `overlay/menu.rs`: the state of a pop-up menu as plain data (`MenuItem`, `MenuState`): which items
  can be chosen, which one is highlighted, and the keys' walk over the items (skipping the ones
  that cannot be chosen, wrapping). A separator is a flag of the item below it (`separated`), not an
  item, so it has no index. No GPUI; plain `#[test]`s.
- `overlay/menu_view.rs`: the menu on screen (`ContextMenu`). It tells its owner what happened with
  `MenuEvent::{Chosen(index), Closed}` and binds Up, Down, Enter and Escape in the key context
  `ContextMenu` (`bind_menu_keys`, called by `bind_main_keys`).
- `shell/file_menu.rs`: what a row asks for. `FileMenuTarget` is built from a row's data by value
  (`commit_file`, `work_tree_file`, `stash_file`) and says which of the three items work and where
  each opens (`Place`: the path at the start commit, and the commit). `with_head` puts `HEAD` in
  the places of a work tree file. `FileMenuRequested` is the typed event the three panels emit
  (`position`, `target`, and the `RowMark` of the row). `target_row` draws the target mark.
- `main_window/file_menu_slot.rs`: the window's side: opening, closing, running an item, marking
  the row, and `connect_file_menus`, which subscribes the details, the uncommitted and the stash
  panels. The panels know nothing of the menu but the request and the mark.
- Per panel, a small `menu.rs` (`commit_details`, `uncommitted`, `stash_details`) holds the row's
  right-press handler, the mark and its accessor.

**The menu component.**

- A menu is not an `overlay::Layer`. The layer takes the whole window's mouse and takes only the
  left press; a menu must let a right press through to the row under it, and the wheel through to
  what scrolls. It shares the layer's `Restore` and `keep_focus`.
- It is `deferred(window-sized element that hears the wheel, containing anchored(panel))`, priority
  2. `anchored` with its default fit mode flips the menu at the right and bottom edges. The panel
  occludes the mouse, so nothing behind it is pressed, hovered or scrolled.
- A press outside is heard in the capture phase (`on_mouse_down_out`). The left and middle press
  close the menu and are stopped; a right press closes it and goes on, so the row under it opens
  its own menu, which is how the menu "moves".
- `observe_window_activation` closes it when the window loses the keyboard.
- The keyboard goes to the menu when it opens and back to what had it when it closes (`Restore`);
  `file_menu_layer` calls `keep_focus` every frame while the menu is open. Row handlers call
  `window.prevent_default()` so the window does not take the keyboard from the right press.
- Nothing is built until a menu opens: the slot is an `Option`, and a row costs one listener.

**Ownership and cost.**

- One slot per window, holding the page it belongs to. It is dropped, without a focus restore, in
  `show_page`, `close_tab_then`, `close_all_tabs` and `reload_page`; with a focus restore when the
  finder or About opens.
- A target is captured by value when the menu opens (path bytes, start commit, which items work),
  never an index into a list, so a refresh does not change an open menu.
- The staged and unstaged rows of the work tree keep their row position, not a copy of the path.
  The untracked rows and the children of an opened untracked folder copy their path once per row.
- Known one-frame window: a tracked row's handler finds its entry by row position at the moment of
  the press. A refresh that changes the list between the painted frame and the press can open the
  menu for the entry that is now at that position. The mark follows the entry the menu was opened
  for, so what is marked is what the menu acts on.

**The one rule for working files.** The uncommitted rows take the name to ask under from
`history_path` in `shell/uncommitted/model.rs`, the rule of the History button and the row icon.
The commit `HEAD` names comes from `MainView::head_of_page`, the one helper, in `open_file_menu`.
There is no second rule in the menu.

**How "File blame" opens.** The menu's "File blame" calls `MainView::open_file_blame(path, start, ..)`.
It opens the screen through the same private `open_history` as `open_file_history` (whose signature
did not change), with the File side wanted and `HistoryEnv.blame` set; the screen keeps the wish
as `HistoryView::blame_wanted()`. The File view reads it in `history::file_view::attach`: after it
has synced with the screen, `if history.blame_wanted()` it calls `set_blame(true)`. So the screen
opens on the File side with "Show blame" on; the blame run is asked for after the text is shown,
with "Detect moved lines" and "Detect copied lines" off. Blame on at open is not saved: each screen
has its own File view, so the next screen opened with "File history" has blame off. "File history"
(the menu, the History button and the row icon) opens the Diff side with blame off.

**Tests.** The state and the rules are plain unit tests. The menu on the test platform
(`tests/context_menu.rs`) and each panel's menu (`tests/file_menu_commit.rs`, `file_menu_wip.rs`,
`file_menu_stash.rs`) run in a window; the work tree ones use real repositories, among them a
staged rename, a rename edited afterwards, a file added then edited, two conflicts and an unborn
branch. The target mark's colours are read back from the painted quads. The File view is given a hand in
place of Git, so the tests check that "File blame" opens the File side with blame on and that a
blame run is asked for after the text.

**Limits.**

- Looked at only on the test platform; never on a real screen on either system.
- The menu has no keyboard way in.
