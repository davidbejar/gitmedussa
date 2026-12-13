# Settings and state

This page describes what state gitMedussa keeps, where it lives while the program runs, and how it reaches the one file the program writes: when the settings file is read, what asks for a save, how saves are batched and kept off the main thread, and how a damaged or newer file is handled. It is for an engineer adding a remembered choice or touching the save path. The file format itself is documented on the [settings file](../development/settings-file.md) page.

## Two kinds of state

| State | Lives in | Remembered between launches? |
|---|---|---|
| Per repository and per load: commits, layout, refs, details, diffs, blame | the views and models of each tab (see the other architecture pages) | no; read again from Git |
| The user's choices: open tabs and the active one, up to 10 recent repositories, the diff layout, word diff, ignore whitespace, whole file, Path or Tree in each right-side panel, column and panel sizes, the left panel's collapsed state, the left panel's folds per repository | the window (`MainView`), the `Sizes` entity, the graph's columns and each panel | yes, in `settings.txt` |

The settings file is **the only file gitMedussa writes**, apart from its own temporary file and backups in the same folder. It never writes into a repository. The file holds the user's folder paths, so it stays on the machine and nothing logs its content.

## The pieces

| Piece | Where | Role |
|---|---|---|
| `Settings`, `TabSet`, `ViewSettings`, `LayoutSettings` | [`crates/gitmedussa-core/src/settings/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/settings) | Plain data, no UI types. `TabSet` holds the rules for opening, closing and reordering tabs and recents |
| `Settings::to_text`, `Settings::parse` | [`settings/text.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/text.rs) | The line format. Reading is tolerant and never fails; writing is stable |
| `SettingsStore` | [`settings/store.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/store.rs) | Holds the settings and the file: reads once, marks changes, saves atomically and only when something changed, optionally off the main thread (`begin_save`, `PendingSave::write`, `finish_save`) |
| `Remembered`, `Saver` and the restore rules | [`crates/gitmedussa/src/session/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/session) | Pure rules for what to restore and when to write; tested without a window |
| The window's side | [`main_window/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/session.rs) | Requests saves, takes the snapshot, runs the writes |
| `Sizes` | [`shell/divider/sizes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/divider/sizes.rs) | One entity per window holding every divider's wanted size and the collapsed flags |

## Start-up: read once, before GPUI

`launch` ([`crates/gitmedussa/src/lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs)) opens the `SettingsStore` before GPUI starts. That one small read (the file is capped at `MAX_FILE_BYTES`, 1 MiB) tells which tab was active, so its history load can start before the window exists (see [Loading the history](loading-history.md)). The restored tabs are created when the window opens; only the active one loads at once, the others when first shown. Benchmark runs open no store, so a benchmark never reads or writes a user's settings.

Where the file lives (`~/Library/Application Support/gitMedussa` on macOS, `%APPDATA%\gitMedussa` on Windows) and how `GITMEDUSSA_SETTINGS_DIR` overrides it are on the [settings file](../development/settings-file.md) page. If no folder can be found, the program keeps settings in memory only.

## While the program runs: asking for a save

What is written is **sampled from the live window when a write starts** (`MainView::settings_snapshot`), not kept up to date event by event. Events only *ask* for a save:

| Event | Source |
|---|---|
| A tab opened, closed, moved or shown | `tab_event` in `main_window/session.rs`, `main_window/tabs.rs` |
| The window activated or deactivated | `observe_window_activation` |
| A divider's size or a panel's collapsed state became final | `Sizes` emits `Settled` on the end of a drag, a reset (double-click) or a collapse change, never while a drag moves |
| A graph column width became final | the graph emits `ColumnsSettled` at the end of a drag or a reset |
| A diff choice (layout, word diff, ignore whitespace, whole file) | `DiffEvent` in `main_window.rs` |
| A file history choice | `HistoryEvent::ChoicesChanged` |

Folds of the left panel are kept in shared cells with no event; they go out with the next write.

## Batching and writing

```mermaid
sequenceDiagram
    participant W as Main thread (MainView)
    participant S as Saver
    participant E as Background executor
    participant F as settings.txt
    W->>S: request_save
    Note over S: start a 400 ms pause (SAVE_PAUSE)
    W->>S: request_save (ignored, a pause runs)
    S->>W: pause over
    W->>W: settings_snapshot, begin_save
    W->>E: PendingSave::write
    W->>S: request_save during the write
    Note over S: one more write is owed
    E->>F: temp file, sync_all, rename
    E-->>W: SaveDone, finish_save
    S->>W: owed write: snapshot and write again
```

- **One pause per burst.** The first request starts a pause of `SAVE_PAUSE` (400 ms); anything asked meanwhile joins it. A restore or opening many tabs makes one write.
- **At most one write in flight.** A change during a write makes exactly one more write after it, not one per change (`Saver`).
- **Off the main thread.** The snapshot is taken on the main thread (it is small), and the write runs on GPUI's background executor.
- **Only when something changed.** The store marks changes and skips a write when there are none.
- **At quit and window close**, the last state is written with one small **synchronous** write on the main thread, while the view is still alive, so nothing is lost to a pause that has not ended.

**The write is atomic** ([`settings/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/file.rs)): a new temporary file in the same folder, `sync_all`, then a rename over `settings.txt`. A reader sees the old file or the new one, never half of one. A read, the final rename or a backup's rename that fails because another program holds the file open for a moment (access denied, or a sharing violation on Windows) is tried again up to `HELD_OPEN_RETRIES` (3) times, 20 ms apart.

## Reading safely

- **Tolerant.** A damaged line is skipped and the rest is kept; a value out of range is "not set" (the default); an unknown key or section is skipped. Reading never panics.
- **Bounded.** At most 100 tabs (`MAX_SAVED_TABS`), 10 recents (`MAX_RECENTS`), 200 fold choices per repository (`MAX_FOLDS_PER_REPO`), sizes up to 4,096 (`MAX_WIDTH`).
- **Skipped keys are dropped on the next save.** The next write contains only what this version knows. One consequence: 0.5.0 reads a file written by 0.5.1 but drops the 0.5.1 `layout.*` sizes and the collapsed left panel when it next saves.
- **A newer format is never written over.** A file whose header names a newer format version is read as far as it is understood and then left alone for the whole run.
- **A damaged file is moved aside, never silently replaced.** A file over 1 MiB, not text, or with no `gitmedussa-settings <n>` header is renamed to `settings.txt.unreadable-<UTC time>` in the same folder (at most `MAX_BACKUPS`, 5, are kept), the program starts with defaults, and the window shows a notice naming the backup. A file that cannot be opened at all is left exactly where it is, and nothing is saved in that session.

<!-- decision: Decisions of 2026-12-10 (interview for iteration 4): gates, tabs, saving, matcher -->
The place, the kind of file and its contents are the maintainer's decisions of 2026-12-10; the details of the format are a working choice of the package that built it. See the [decision records](../decisions/index.md).

## Dividers and sizes

Every panel edge and column edge uses one shared divider ([`shell/divider/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/shell/divider)). A view that has one gives a `Spec`: the name of the saved size (`LayoutKey`: left panel, right panel, history list, blame gutter) and its limits (default, minimum, maximum). The `Sizes` entity holds the wanted sizes for all tabs; `model::shown` computes what is actually drawn in a window that is too small, without changing the wanted sizes. A size dragged back to the default is saved as "not set". The graph's columns keep their own keys and code in [`graph/columns.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/columns.rs). Nothing in `Sizes` runs while nothing changes: no timer, no task.

## A second copy of the program

Nothing stops two copies of gitMedussa from running at once; the code has no single-instance check. The one case it handles explicitly: a copy that found the file had to be moved aside, and then found it already gone (most likely another copy, started at the same moment, moved it first), writes nothing for the rest of its run, so it never overwrites the other copy's new file. What happens otherwise when two copies save was not examined for this page.
