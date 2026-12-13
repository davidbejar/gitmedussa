# The shared divider and the saved layout

How the panes are resized with one shared divider, how sizes are saved, and the settings compatibility rule (fix round 0.5.1, package 3). An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0113](../../decisions/adr/0113-give-each-saved-size-exactly-one-settings-key.md). Moved whole from "Fix round 0.5.1 (package 3): the shared divider and the saved layout" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

What the user sees and the rules are in the
[design note](../../design/notes/shared-divider.md) and the [design records](../../decisions/design/index.md).
The choices below are the package author's working choices unless a decision is named.

**Modules** (`crates/gitmedussa/src/shell/divider/`).

- `model.rs`: the arithmetic of a row of panes, pure numbers in logical pixels. `Limits`
  (default, minimum, maximum) and `Pane` (limits and wanted size); `shown` cuts the wanted sizes
  when the row is too short, in the order the panes are given, never under a minimum and never
  changing the wanted sizes; `flexible`, `room` and `dragged` are the drag. `NaN` is the default,
  infinities are cut to the limit, a row that is not a number or is negative counts as zero.
  Nothing allocates: `shown` takes and gives arrays.
- `sizes.rs`: the entity `Sizes`, one per window: the wanted sizes and the collapsed flags (a
  `LayoutSettings`), the divider being dragged and a flag that something changed. It notifies on
  every change and sends `Settled` when a change is final: a drag ended, a reset, a collapse
  change. Never while a drag moves. It owns no task, no timer and no observer.
- `handle.rs`: the element `Divider` (a `RenderOnce`): the strip, the cursor, `on_drag` and
  `on_drag_move` for the drag (called on every move of that payload type, so the drag goes on
  outside the strip and outside the window), a mouse up listener over the strip and one outside it
  that end the drag, and `on_click` with a click count of two for the reset.
- `mod.rs`: the guide for the authors of the next dividers, with an example, `Side` (which side of
  its divider the pane lies on; the right panel's pane lies on the right) and `Spec` (a key and
  its limits).
- The main window holds the `Entity<Sizes>`, subscribes to `Settled` (it asks for a save) and
  observes it (it redraws).

**The settings key and its compatibility rule** (`crates/gitmedussa-core/src/settings/`).

- `LayoutKey` names the saved sizes: left panel, right panel, history list, blame gutter.
  `LayoutSettings` holds an `Option<f32>` per key (`None` is the
  default; a size that is not a number, not over zero or over 4096 is `None`) and the two collapsed
  flags. It replaces `PanelSettings`. Sizes are in logical pixels. One set for the application.
- File keys: the panels keep the keys of 0.5.0 (`panel.left`, `panel.right`,
  `panel.details_collapsed`, the last one written always), the new ones are `layout.history_list`,
  `layout.blame_gutter`, and `layout.left_collapsed` (written only when it is on). The format
  version stays 1.
- **Storage rule** (the orchestrator's instruction, a working choice, not a decision of the
  maintainer): a saved size has exactly one key. A divider that exists in 0.5.0 keeps its 0.5.0
  key (`panel.left`, `panel.right`, and the graph's `columns.*`); only a new divider gets a
  `layout.*` key. So there are no `layout.graph_*` keys: nothing released writes them, and the
  graph package wires the save of its own columns. The right panel's collapsed flag has one key,
  `panel.details_collapsed`, and one field in the model (`right_collapsed`). Today the right
  panel's collapse follows the selection and the window does not use the stored flag; the
  side-panels package decides its use. (Package 4: unused, see below.)
- A file of 0.5.0 loads with its panel widths and the defaults for the rest. A file of 0.5.1 is
  read by 0.5.0 without trouble: that reader counts a key it does not know as an unknown line,
  and only a damaged line makes a notice; an unknown line gives no notice and no backup. This was
  checked by running the store's test with the lines 0.5.1 writes against the reader of 0.5.0
  before the reader was changed (`keys_this_version_does_not_know_are_skipped_and_never_make_the_file_unreadable`).
  What 0.5.0 skips it drops at its next save: going back to 0.5.0 loses the new sizes and the
  collapsed left panel, and keeps the panel widths.
- A value that is not a number, is negative, is zero or is over 4096 is read as "not set" for that
  one key and counts as a damaged line, as the column widths always did.

**Saving.** A change that is final asks for a save with the window's usual path: one pause, then
the snapshot is taken on the main thread and the write runs on the background executor. Nothing
is written while a drag moves. (Package 4 converted the right panel's edge too: it has no save of
its own any more.)

**Cost when nothing is dragged.** No observer, timer or task runs while idle: `Sizes` has none;
the window's observer of it runs only when it notifies. The element registers its listeners in
paint as every element does, and its drag-move listener returns at once unless a drag of its own
type is active. The arithmetic uses fixed arrays.

**Tests.** `divider/model.rs` (pure, 21 tests), `tests/divider_sizes.rs` (the entity),
`tests/divider_host.rs` (a window that is not the main window, with the pane on either side), and
`tests/left_divider.rs` (the main window: written once at the end of a drag, double-click, a new
window with the saved file, a narrow window, a saved width over the maximum). In the core,
`settings/text.rs` and `settings/store.rs`.

**Limits.** Not seen on a screen: the look of the strip and its tint, the cursor.
