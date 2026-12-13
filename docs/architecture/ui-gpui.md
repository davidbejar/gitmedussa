# Interface layer (GPUI)

This page describes how gitMedussa's interface is built on GPUI, the GPU-drawn interface library of the Zed editor: why it was chosen, how it is pinned, how the window is put together from entities and views, how long lists and custom drawing are done, how keys and actions work, and how the interface is tested. It is for an engineer who will write or review interface code.

## Why GPUI

The toolkit was chosen by measurement. The same small throwaway probe, a commit graph over 100,000 commits, was built in GPUI and in Slint and measured on the maintainer's Mac and in a Windows virtual machine, against pass marks set beforehand. Neither passed every mark: GPUI missed the two frame-timing marks (85.96 to 88.83 % of scroll frames on time against a mark of 95 %, and frames over 33 ms), and Slint missed start-up and idle memory. Read strictly, the decision rule said to stop and reconsider. On 2026-12-02 the maintainer set the frame-timing marks aside for GPUI after watching it scroll, judging them stricter than the goal needs, and preferred how GPUI draws the graph's lines. That is a maintainer decision that overrides the rule, not a clean pass. Cold start and Windows were not measured for either toolkit.

<!-- decision: UI toolkit (Decided table) -->
<!-- decision: UI parts (Decided table) -->
The decision, and the later choice to build the interface's parts directly on GPUI rather than adopt the `gpui-component` library (its trial missed the start-up, idle memory and binary size limits), are in the [decision records](../decisions/index.md); the numbers are in the [toolkit probe results](../research/ui-toolkit-probe-results.md).

## The pin

GPUI is not taken from crates.io. The workspace takes `gpui` and `gpui_platform` straight from the Zed repository at one commit, `0b8d056a5f11bb26f25ab3370523102612b20d84` (2026-12-05), and repeats the `[patch.crates-io]` entries GPUI's own workspace needs (see [Crates and dependencies](crates.md)). The pin moved there on 2026-12-10 for an upstream fix: a macOS window stopped drawing after an external display slept and woke. Every commit with that fix also makes `App::open_window` return a `Task` that opens the window when it runs, so the product's `open_main_window*` functions return that task.

<!-- decision: Decision of 2026-12-10 (fix round after iteration 3): the GPUI pin -->
See the [decision records](../decisions/index.md). Moving the pin is a deliberate act, because GPUI's interface changes between commits.

The project keeps its own rule book for this exact GPUI, with each rule citing the pinned source, in [`.claude/skills/gpui-rules/SKILL.md`](https://github.com/davidbejar/gitmedussa/blob/main/.claude/skills/gpui-rules/SKILL.md). Some facts on this page come from it and are marked so. Per that rule book, GPUI renders with Metal on macOS and with DirectX 11 on Windows; on macOS the product builds GPUI with `runtime_shaders`, so shaders are compiled at run time and the build needs no Xcode `metal` compiler.

## Start-up

`launch` in [`crates/gitmedussa/src/lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs):

1. Reads the settings and starts the active tab's history load, before GPUI exists (see [Loading the history](loading-history.md)).
2. `gpui_platform::application().with_quit_mode(QuitMode::LastWindowClosed).run(...)`: closing the window quits the program.
3. Binds the key maps of each view and installs the macOS menus.
4. Opens the main window (1280 by 800, at least 1000 by 600). On Windows the native title bar is made dark first, before the root view is built and before the first draw ([`title_bar.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/title_bar.rs) calls `DwmSetWindowAttribute` with `DWMWA_USE_IMMERSIVE_DARK_MODE`, and on Windows 11 `DWMWA_CAPTION_COLOR` and `DWMWA_TEXT_COLOR`), and again whenever the window's appearance changes, since GPUI resets it from the system theme.
5. After the first draw, wires what needs the window handle: the Git silence prompt, the settings store, and the benchmark modes when asked for.

## Entities and views

GPUI state lives in **entities**, owned by the `App` and reached through handles; a **view** is an entity that renders. Views talk through **events** (`cx.emit` and `cx.subscribe`) and **observation** (`cx.notify` and `cx.observe`), never by holding each other's state.

```mermaid
classDiagram
    class MainView {
        tabs and pages
        actions and menus
        settings link
    }
    class RepositoryPage {
        PageId
        folder
    }
    class GraphView {
        Session
        CommitSearch
    }
    class DiffView {
        DiffDocument
    }
    class HistoryView {
        Model
        HistorySource
    }
    class FileView {
        BlameModel
    }
    class Sizes {
        LayoutSettings
    }
    MainView "1" --> "*" RepositoryPage
    RepositoryPage --> GraphView
    RepositoryPage --> DiffView
    RepositoryPage --> HistoryView
    HistoryView --> FileView
    MainView --> Sizes
```

- **`MainView`** ([`main_window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window.rs)) is the root: tab bar, toolbar, the panels, and slots for the finder, the About card, the file history screen and the right-click menu. It owns the window's actions.
- **`RepositoryPage`** ([`page.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/page.rs)) is everything of one tab, with a `PageId`. Tasks and subscriptions of a page carry its id and look the page up through the window, so work for a closed tab finds nothing and stops.
- **`GraphView`**, **`DiffView`**, **`HistoryView`** and its **File view** are described on their own pages ([Graph layout](graph-layout.md), [Diffs](diff.md), [File history and blame](history-and-blame.md)).
- **`Sizes`** holds every divider's size for the whole window (see [Settings and state](settings-and-state.md)).

The left panel, the right panel (commit details, uncommitted changes, stash details), the status bar and the welcome screen live under [`shell/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/shell).

**Wide and compact layout.** The graph chooses its layout from the width the centre would have with both side panels open at their saved widths (`panels::open_centre` in [`shell/panels.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/panels.rs)), so collapsing a panel never switches the layout. When that width is at least 734 pixels, the graph shows six columns with a header (branch and tag labels, graph, message, author, date, SHA); narrower, it uses a compact layout with no header and one relative-date column. With the default panel widths (240 and 380), a window of the default 1280 points is therefore always compact (1280 - 240 - 380 = 660). The column arithmetic is pure ([`graph/columns.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/columns.rs)) and tested without a window.

## Async work

GPUI runs async tasks on two executors. **Foreground tasks** (`cx.spawn`) run on the main thread and may touch entities; **background tasks** (`cx.background_spawn`) run on GPUI's thread pool and must not. The product uses three patterns, described with examples on the [Threads and tasks](threads-and-tasks.md) page:

- a core thread with a sink that sends on a channel, drained by a foreground task that applies everything queued and notifies once;
- a foreground task that awaits a blocking read on the background executor, then updates its view if the result is still current;
- background timers for pauses (the settings save, the blame settle delay, the refresh retry).

## Long lists

Every list that can be long is a GPUI `uniform_list`, which builds elements only for the visible range; all its rows have one height, so the list lays them out by arithmetic. The product has seven: the graph, the one-column graph, the file history list, the commit details' file list, the left panel, the stash details' file list and the uncommitted changes list. The row closure fills a small reusable buffer for the visible range (for the graph, the layout's `RowWindow` and the text cache) and never makes one element per row of the history.

## Custom painting

Where elements would cost too much, the product paints with GPUI's `canvas` and the window's paint calls: quads for straight lines and rectangles, `PathBuilder` paths for curves, and shaped text. Fourteen files use `canvas`: the graph's edges and its lanes, the snake head, its tail and the stash head, the graph and diff scrollbars, the diff body and the Diff view, the File view's body, the logo, the history icon, the commit-details glyph and the text input. The rules the painting follows come from the rule book: draw thin lines in whole device pixels so they stay sharp at fractional scales (rule P10), and paint curves as one path per colour (rule P3), as described on the [Graph layout](graph-layout.md) page.

**Icons** are not canvases: each is its own small element that paints a path, and the path for a given icon, size and position is built once and kept in a cache of two generations of 128 shapes ([`shell/left_panel/icons.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/left_panel/icons.rs)).

**Text.** The interface uses the system font; code, ids and commands use the system's monospace font, Menlo on macOS and Consolas on Windows ([`theme.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/theme.rs)). GPUI has no text box, so the product has its own ([`shell/text_input/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/shell/text_input)), with selection, the clipboard, and the platform's text input protocol (`EntityInputHandler`).

## Keys, actions and focus

Keyboard commands are GPUI **actions**, declared with `actions!` and bound with `KeyBinding::new` to a **key context**, the name an element gives itself with `key_context`. A key goes to the focused element and up through its parents until one of them handles it.

| Key context | Where | Examples of its keys |
|---|---|---|
| `MainWindow` | the root | open, close tab, next and previous tab, tabs 1 to 9, the two panels, search, refresh, finder, quit (macOS) |
| `GraphView` | the graph | Up, Down, Escape |
| `DiffView` | the Diff view | Escape, Up, Down, Page Up and Down, Home, End |
| `FileHistory`, `FileView` | the file history screen | moving in the list and the file |
| `Finder` | the finder | Page Up and Down |
| `Overlay`, `ContextMenu` | overlays and the right-click menu | Escape, moving and choosing |
| `TextInput` | every text box | editing, selection, clipboard |

The platform modifier is `cmd` on macOS and `ctrl` on Windows. The details panel key, `ctrl-alt-b`, is bound on Windows only when no text box is focused, because Ctrl+Alt is AltGr on some keyboards. The full list of keys is in the [keyboard shortcuts](../guide/shortcuts.md) page of the user guide.

## Testing the interface

GPUI has a test platform with no real window, which the product's tests use through `#[gpui::test]`, `TestAppContext` and `VisualTestContext`. Tests open a real `MainView`, type keys and click, and read back state, painted quads and, for the painted parts, a record of what was painted. Code the test platform cannot observe (pixel painting, window size and placement, the program's entry point, quitting) may be written without a test under a standing exception the maintainer approved on 2026-12-04; everything else is written test first. The project's [testing page](../development/testing.md) has the details.

## Limits

- Screen readers are not a goal of the application.
- What the test platform cannot see (real rendering, the look of a glyph at a fractional scale, real system input) is checked by hand on a screen, and much of 0.5.1 was not.
- The window's memory depends on how many drawables GPUI's macOS renderer keeps, which the product does not control; see [Memory](memory.md).
