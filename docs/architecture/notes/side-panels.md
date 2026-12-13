# The side panels

How the two side panels are sized, collapsed and saved, and what was added after review (fix round 0.5.1, package 4). An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0113](../../decisions/adr/0113-give-each-saved-size-exactly-one-settings-key.md). Moved whole from "Fix round 0.5.1 (package 4): the side panels" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

What the user sees is in the
[design note](../../design/notes/side-panels.md) and the [design records](../../decisions/design/index.md).

**What is saved.**

- Widths: both panels are in `Sizes` now. The window keeps no width of its own (`right_width` and
  the code that wrote it into the snapshot are gone), and the snapshot is the entity's
  `to_settings()`. A saved width is read through `Sizes::wanted`, so it is cut to the limits when
  drawn and kept as it was in the file until the user drags.
- Collapse: `layout.left_collapsed` is the left panel's state, set through
  `Sizes::set_collapsed(Side::Left, ..)`, which notifies and sends `Settled` (one save after the
  pause, never one per frame). `panel.details_collapsed` is carried through unchanged and not
  written from the window's state: the right panel's collapse is `shell::collapse::Collapse`,
  which follows the selection.
- The window's `settings_snapshot` therefore has two sources of truth fewer than before.

**Modules.**

- `shell/panel_strip.rs`: the strip and the header control, shared by the two panels, so that
  both have the same width, the same stacked letters and the same click. The test selectors are
  `left-panel-strip`, `right-panel-strip`, `…-strip-glyph`, `…-strip-letter-<n>`, and
  `left-panel-close`, `right-panel-close`.
- `shell/left_panel/icons.rs`: `Icon::SidebarLeft` and `Icon::SidebarRight`, two op lists that are
  mirror images (tested), drawn by the existing path painter.
- `shell/panels.rs`: `drawn_widths(left, right, left_open, right_open, total)` cuts only open
  panels, the right one first; `left_edge` and `right_edge` give what a drag of the other panel
  leaves room for; `tooltip_with_key`. The old drag code (`clamp_right`, `handle`, `Edge`,
  `PanelHandle`, `drag_panel`) is removed.
- `main_window.rs`: `left_panel_open`, `set_left_panel_open`, the two actions
  `ToggleBranchesPanel` and `ToggleDetailsPanel` (handled on the shell, so they do nothing behind
  the finder), the two key constants and their bindings.
- `shell/divider/handle.rs`: the line (`hover_line`, `held_line`, `LINE_WIDTH`), a child of the
  strip shown with `group_hover` and, while held, from the drag state of `Sizes`. A hidden strip
  costs nothing; the line is one more quad only while shown.

**Cost.** Nothing runs at rest: no timer, no task, no observer was added. A collapsed left panel
builds a strip instead of the panel and its list; its entity stays. The tooltips' strings are
built once (`OnceLock`).

**Tests.** `tests/right_divider.rs`, `tests/left_collapse.rs`, `tests/side_panel_keys.rs` (with
`_diff` and `_history`, which need their own common module), the new cases of
`tests/divider_host.rs`, `tests/left_panel_window.rs` and `tests/finder_sources_tabs.rs`, and
unit tests in `panels.rs`, `icons.rs` and `finder/commands.rs`.

**Added after review.** `PanelView::read_refs_now` takes in refs that were announced while the
panel was collapsed; `MainView::set_left_panel_open(true)` calls it before the change that
redraws, so the first frame after opening shows the current refs. `toggle_details_context(mac)`
gives the right panel key's context (none on macOS, `!TextInput` elsewhere). GPUI evaluates a
negated predicate as false on an empty context stack, so a lookup through the window finds that
binding only with something focused; the finder's key-hint test therefore reads the keymap itself.

The window's shell element has the key context `MainWindow`. Without a context of its own, with
nothing inside the window focused (the welcome screen) the context stack is empty and the
Windows form of the right panel key (`!TextInput`) is false there, so it did nothing; the Windows
CI run found it. A test binds that form on any host and tries it on the welcome screen.
