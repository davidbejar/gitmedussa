# Interface layer (GPUI)

This page describes how gitMedussa's interface is built on GPUI, the GPU-drawn interface library of
the Zed editor, for an engineer who will write or review interface code.

## GPUI in brief

GPUI keeps the interface's state in **entities**, owned by the application and reached through
handles. A **view** is an entity that draws: its `render` returns a tree of elements (boxes, text,
lists, custom canvases), which GPUI lays out and paints on the GPU. Views talk through **events**
(`cx.emit` and `cx.subscribe`) and **observation** (`cx.notify` and `cx.observe`), never by
holding each other's state.

Nothing is drawn on a timer. Per the project's rule book for GPUI (below), `cx.notify` only marks a view and its window as needing a new frame. Repeated notifies in one cycle
count once, and the window is drawn when the system asks for a frame. An idle window therefore draws nothing; the
benchmark's idle reading of 0.00 % of a core agrees. On macOS, GPUI also stops drawing a window
that is not visible.

GPUI runs `async` tasks on two executors. **Foreground tasks** (`cx.spawn`) run on the main thread
and may touch entities. **Background tasks** (`cx.background_spawn`) run on GPUI's thread pool and
must not. How the product uses both is on [Threads and tasks](threads-and-tasks.md).

## Why GPUI

The toolkit was chosen after a measured comparison. The same small throwaway probe, a commit graph
over 100,000 commits, was built in GPUI and in Slint and measured on the maintainer's Mac against
pass marks set beforehand. Neither passed every mark. GPUI missed the two frame-timing marks (85.96
to 88.83 % of scroll frames on time against a mark of 95 %, and frames over 33 ms); Slint missed
start-up and idle memory. Read strictly, the decision rule said to stop and reconsider. On
2026-12-02 the maintainer set the frame-timing marks aside for GPUI after watching it scroll,
judging them stricter than the goal needs, and preferred how GPUI draws the graph's lines. That is a
maintainer decision that overrides the rule, not a clean pass. Cold start and Windows were not
measured for either toolkit. How the shipped product's frames compare is in the
[overview's limits](overview.md#limits-and-open-questions).

The interface's parts are built directly on GPUI rather than on the `gpui-component` library,
whose trial missed the start-up, idle memory and binary size limits. Both decisions are recorded, [ADR-0022](../decisions/adr/0022-use-gpui-for-the-interface.md) (GPUI for the interface) and [ADR-0039](../decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md) (the parts built directly on GPUI); the numbers are in the [toolkit probe results](../research/ui-toolkit-probe-results.md).

## The pin

GPUI is not taken from crates.io. The workspace takes `gpui` and `gpui_platform` straight from
GPUI's own repository, `zed-industries/gpui`, at one commit,
`8033604e6b36262fd4548998ff5d0091d824ff37` (2026-12-29); see
[Crates and dependencies](crates.md#the-pinned-gpui-revision). It moved there in version 0.6.2;
before that, the pin was a commit of the Zed repository, where GPUI lived until late 2026.

Two things in the product come from how GPUI behaves at these commits. `App::open_window` returns a
`Task`, so the product's `open_main_window*` functions return one too. And the window size given to
GPUI is that of the visible frame, title bar included, while the product's sizes are those of the
content. So before the window exists,
[`window_frame.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/window_frame.rs)
asks the system what its frame adds, and `launch` gives GPUI the frame around a content of 1280 by
800: the window opens at its final size, with no resize after it. On Windows the thickness of the
thin visible border cannot be asked before the window exists and is taken by rule, so there `launch`
also checks the content's size after the open and corrects it if the rule was wrong.

The first pins are recorded in [ADR-0040](../decisions/adr/0040-pin-gpui-to-one-zed-commit.md), moved by [ADR-0098](../decisions/adr/0098-move-the-gpui-pin-past-the-display-sleep-fix.md) (accepted, with parts that are working choices). Moving the pin is a deliberate act, because GPUI's interface changes between commits.

The project keeps its own rule book for this exact GPUI, with each rule citing the pinned source, in
[`.claude/skills/gpui-rules/SKILL.md`](https://github.com/davidbejar/gitmedussa/blob/main/.claude/skills/gpui-rules/SKILL.md).
Some facts on this page come from it and are marked so. Per that rule book, GPUI renders with Metal
on macOS and with DirectX 11 on Windows. On macOS the product builds GPUI with `runtime_shaders`, so
shaders are compiled at run time and the build needs no Xcode `metal` compiler. Compiling them ahead of
time was [compared and not taken up](../benchmarks/shaders-comparison.md) (2026-12-31).

## Start-up

`launch` in [`crates/gitmedussa/src/lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs)
first starts the active tab's history load, before GPUI exists (see
[Loading the history](loading-history.md#starting-a-load-before-the-window-exists)). Then it runs
GPUI with `QuitMode::LastWindowClosed`, so closing the window quits the program. It binds the key
maps of each view, installs the macOS menus, and opens the main window: 1280 by 800 points, at
least 1000 by 600. After the first draw it wires what needs the window handle: the Git silence
prompt, the settings store, and the benchmark modes when asked for.

On Windows the native title bar is made dark before the root view is built and before the first
draw. [`title_bar.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/title_bar.rs)
calls `DwmSetWindowAttribute` with `DWMWA_USE_IMMERSIVE_DARK_MODE`, and on Windows 11
`DWMWA_CAPTION_COLOR` and `DWMWA_TEXT_COLOR`. It does so again whenever the window's appearance
changes, since GPUI resets it from the system theme.

## The window's views

```mermaid
flowchart TB
    subgraph root["MainView: the root view"]
        mainv["MainView: tab bar, toolbar, search box, status bar, actions"]
        sizesv["Sizes: every divider's size"]
        subgraph overlays["Overlay slots"]
            fview["FinderView"]
            cmenu["ContextMenu"]
            aboutv["About card"]
        end
        pagev["RepositoryPage, one per tab"]
        subgraph page["The views of a page"]
            gview["GraphView"]
            dview["DiffView, while a diff is open"]
            hview["HistoryView and File view, while open"]
            leftp["Left panel: PanelView"]
            rightp["Right panel: details, uncommitted, stash"]
        end
    end
    mainv --> sizesv
    mainv --> fview
    mainv --> cmenu
    mainv --> aboutv
    mainv --> pagev
    pagev --> gview
    pagev --> dview
    pagev --> hview
    pagev --> leftp
    pagev --> rightp
    gview -. "SelectionChanged, GraphEvent" .-> mainv
    rightp -. "FileSelected, FileHistoryRequested" .-> mainv
    dview -. "DiffEvent" .-> mainv
    hview -. "HistoryEvent" .-> mainv
    leftp -. "PanelEvent" .-> mainv
    fview -. "FinderEvent" .-> mainv
    sizesv -. "Settled" .-> mainv
```

Solid arrows are ownership: `MainView` holds the pages, and each `RepositoryPage` holds its views.
Dashed arrows are events. `MainView` subscribes to them. Its handlers (many in
[`graph/wiring.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/wiring.rs))
apply each to the other views: a selection in the graph to the details panel, a file chosen there to
a new Diff view, a settled size to a save. The diagram shows the main events only.

- **`MainView`** ([`main_window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window.rs))
  is the root: tab bar, toolbar, the panels, and slots for the finder, the About card, the file
  history screen and the right-click menu. It owns the window's actions.
- **`RepositoryPage`** ([`page.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/page.rs))
  is everything of one tab, with a `PageId`. Tasks and subscriptions of a page carry its id and look
  the page up through the window, so work for a closed tab finds nothing and stops.
- **`GraphView`**, **`DiffView`**, **`HistoryView`** and its **File view** are described on their
  own pages ([Graph layout](graph-layout.md), [Diffs](diff.md),
  [File history and blame](history-and-blame.md)).
- The left panel, the right panel (commit details, uncommitted changes, stash details), the status
  bar and the welcome screen live under
  [`shell/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/shell).

### Wide and compact layout

The graph chooses its layout from the width the centre would have with both side panels open at
their saved widths (`panels::open_centre` in
[`shell/panels.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/panels.rs)),
so collapsing a panel never switches the layout. When that width is at least 734 pixels, the graph
shows six columns with a header (branch and tag labels, graph, message, author, date, SHA).
Narrower, it uses a compact layout with no header and one relative-date column. With the default
panel widths (210 and 330), a window of the default 1280 points is therefore wide
(1280 - 210 - 330 = 740). The column arithmetic is pure
([`graph/columns.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/columns.rs))
and tested without a window.

### Dividers and sizes

Every panel edge and column edge uses one shared divider
([`shell/divider/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/shell/divider)).
A view that has one gives a `Spec`: the name of the saved size (`LayoutKey`: left panel, right
panel, history list, blame gutter) and its limits (default, minimum, maximum). The `Sizes` entity
holds the wanted sizes for all tabs. `model::shown` computes what is actually drawn in a window that
is too small, without changing the wanted sizes. A size dragged back to the default is saved as "not
set". The graph's columns keep their own keys and code in
[`graph/columns.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/columns.rs).
Nothing in `Sizes` runs while nothing changes: no timer, no task. How sizes are saved is on
[Settings and state](settings-and-state.md).

## Long lists

Every list that can be long is a GPUI `uniform_list`, which builds elements only for the visible
range. All its rows have one height, so the list lays them out by arithmetic. The product has seven
(listed in the [reference](reference.md#the-window)). The row closure fills a small reusable buffer
for the visible range (for the graph, the layout's `RowWindow` and the text cache) and never makes
one element per row of the history.

## Custom painting

Where elements would cost too much, the product paints with GPUI's `canvas` and the window's paint
calls: quads (filled rectangles) for straight lines and rectangles, `PathBuilder` paths for curves,
and shaped text. Fourteen files use `canvas`, among them the graph, the snake head and its tail, the
stash head, the scrollbars and the diff body; the list is in the [reference](reference.md#the-window).
The rule book gives the rules the painting follows. Thin lines are drawn in whole device pixels so
they stay sharp at fractional scales (its rule P10), and curves are painted as one path per colour
(its rule P3), as described on the [Graph layout](graph-layout.md) page.

**Icons** are not canvases. Each is its own small element that paints a path, and the path for a
given icon, size and position is built once and kept in a cache of two generations of 128 shapes
([`shell/left_panel/icons.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/left_panel/icons.rs)).

**Text.** The interface uses the system font; code, ids and commands use the system's monospace
font, Menlo on macOS and Consolas on Windows ([`theme.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/theme.rs)).
GPUI has no text box, so the product has its own
([`shell/text_input/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/shell/text_input)),
with selection, the clipboard, and the platform's text input protocol (`EntityInputHandler`).

## Keys, actions and focus

Keyboard commands are GPUI **actions**, declared with `actions!` and bound with `KeyBinding::new` to
a **key context**, the name an element gives itself with `key_context`. A key goes to the focused
element and up through its parents until one of them handles it. The key contexts (`MainWindow`,
`GraphView`, `DiffView`, `FileHistory`, `FileView`, `Finder`, `Overlay`, `ContextMenu`,
`TextInput`) and examples of their keys are in the [reference](reference.md#the-window).

The platform modifier is `cmd` on macOS and `ctrl` on Windows. The details panel key, `ctrl-alt-b`,
is bound on Windows only when no text box is focused, because Ctrl+Alt is AltGr on some keyboards.
The full list of keys is in the [keyboard shortcuts](../guide/shortcuts.md) page of the user guide.

## Testing the interface

GPUI has a test platform with no real window, which the product's tests use through
`#[gpui::test]`, `TestAppContext` and `VisualTestContext`. Tests open a real `MainView`, type keys
and click, and read back state, painted quads and, for the painted parts, a record of what was
painted. Code the test platform cannot observe (pixel painting, window size and placement, the
program's entry point, quitting) may be written without a test, under a standing exception the
maintainer approved on 2026-12-04; everything else is written test first. The project's
[testing page](../development/testing.md) has the details.

## Limits and open questions

- **Screen readers** are not a goal of the application.
- **Not seen on a screen.** What the test platform cannot see (real rendering, the look of a glyph
  at a fractional scale, real system input) has to be checked by hand. For 0.5.1, the fix round's
  record says nothing of the round was seen on a screen. Its checklist names the stash head, the
  divider lines, the side-bar glyph and strips, the pinned blame entry, the uncommitted row's marker
  in the history list, and the cached icons.
- **The default window is compact.** At 1280 points with the default panel widths the graph uses
  its compact layout, so the six-column header does not show by default. Whether that is intended
  is an open question for the maintainer.
- **The pinned GPUI.** GPUI is published for Zed's own use, with no promise of a stable interface.
  Each move of the pin can change the product's interface code, and the project depends on the Zed
  repository staying available.
- **Drawables.** The window's memory depends on how many drawables GPUI's macOS renderer keeps,
  which the product does not control; see [Memory](memory.md).
- **Windows.** See the [overview's limits](overview.md#limits-and-open-questions) for what has been tried on Windows. The dark title bar of 0.5.0 is the only interface part the maintainer has
  seen there. Specific here: rendering with DirectX 11, Consolas, the fractional scales and
  Ctrl+Alt+B on an AltGr keyboard.