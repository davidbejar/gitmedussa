# Settings and state

This page describes what state gitMedussa keeps and how it reaches the settings file: when the file
is read, what asks for a save, how saves are batched, and how a damaged or newer file is handled.
The file format is on the [settings file](../development/settings-file.md) page.

## Two kinds of state

| State | Lives in | Remembered between launches? |
|---|---|---|
| Per repository and per load: commits, layout, refs, details, diffs, blame | the views and models of each tab (see the other architecture pages) | no; read again from Git |
| The user's choices: open tabs and the active one, up to 10 recent repositories, the diff layout, word diff, ignore whitespace, whole file, Path or Tree in each right-side panel, column and panel sizes, the left panel's collapsed state, the left panel's folds per repository | the window (`MainView`), the `Sizes` entity, the graph's columns and each panel | yes, in `settings.txt` |

The settings file is **the only file gitMedussa writes**, apart from its own temporary file and
backups in the same folder. It never writes into a repository. The file holds the user's folder
paths, so it stays on the machine and nothing logs its content.

## The pieces

The core holds the data and the file:

- `Settings`, `TabSet`, `ViewSettings` and `LayoutSettings` in
  [`crates/gitmedussa-core/src/settings/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/settings)
  are plain data with no UI types. `TabSet` holds the rules for opening, closing and reordering tabs
  and recents.
- `Settings::to_text` and `Settings::parse`
  ([`settings/text.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/text.rs))
  are the line format. Reading is tolerant and never fails; writing is stable.
- `SettingsStore` ([`settings/store.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/store.rs))
  holds the settings and the file. It reads once, marks changes, and saves atomically and only when
  something changed, optionally off the main thread (`begin_save`, `PendingSave::write`,
  `finish_save`).

The application decides when to save: `Remembered`, `Saver` and the restore rules in
[`crates/gitmedussa/src/session/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/session)
are pure rules, tested without a window, and
[`main_window/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/session.rs)
requests saves, takes the snapshot and runs the writes. `Sizes`
([`shell/divider/sizes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/divider/sizes.rs))
is one entity per window holding every divider's wanted size and the collapsed flags.

## Start-up: read once, before GPUI

`launch` ([`crates/gitmedussa/src/lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs))
opens the `SettingsStore` before GPUI starts. That one small read (the file is capped at 1 MiB)
tells which tab was active, so its history load can start before the window exists (see
[Loading the history](loading-history.md#starting-a-load-before-the-window-exists)). Benchmark runs
open no store, so a benchmark never reads or writes a user's settings.

Where the file lives (`~/Library/Application Support/gitMedussa` on macOS, `%APPDATA%\gitMedussa`
on Windows) and how `GITMEDUSSA_SETTINGS_DIR` overrides it are on the
[settings file](../development/settings-file.md) page. If no folder can be found, the program keeps
settings in memory only.

## While the program runs: asking for a save

What is written is **sampled from the live window when a write starts**
(`MainView::settings_snapshot`). It is not kept up to date event by event; events only *ask* for a
save:

Tab changes, window activation, a divider or column that has settled after a drag, and a diff or
file history choice each ask for one. The events and their sources are listed in the
[reference](reference.md#settings).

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

- **One pause per burst.** The first request starts a pause of 400 ms; anything asked meanwhile
  joins it. A restore or opening many tabs makes one write.
- **At most one write in flight.** A change during a write makes exactly one more write after it,
  not one per change (`Saver`).
- **Off the main thread.** The snapshot is taken on the main thread (it is small), and the write
  runs on GPUI's background executor.
- **Only when something changed.** The store marks changes and skips a write when there are none.
- **At quit and window close**, the last state is written with one small **synchronous** write on
  the main thread, while the view is still alive, so nothing is lost to a pause that has not ended.

**The write is atomic** ([`settings/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/file.rs)):
a new temporary file in the same folder, `sync_all`, then a rename over `settings.txt`. A reader sees
the old file or the new one, never half of one. Another program may hold the file open for a moment
(access denied, or a sharing violation on Windows). A read, the final rename or a backup's rename
that fails that way is tried again up to 3 times, 20 ms apart.

## Reading safely

- **Tolerant.** A damaged line is skipped and the rest is kept; a value out of range is "not set"
  (the default); an unknown key or section is skipped. Reading never panics.
- **Bounded.** At most 100 tabs, 10 recents, 200 fold choices per repository and sizes up to 4,096
  are read (the constants are in the [reference](reference.md#settings)).
- **Skipped keys are dropped on the next save.** The next write contains only what this version
  knows. One consequence: 0.5.0 reads a file written by 0.5.1 but drops the 0.5.1 `layout.*` sizes
  and the collapsed left panel when it next saves.
- **A newer format is never written over.** A file whose header names a newer format version is
  read as far as it is understood and then left alone for the whole run.
- **A damaged file is moved aside, never silently replaced.** A file over 1 MiB, not text, or with
  no `gitmedussa-settings <n>` header is renamed to `settings.txt.unreadable-<UTC time>` in the same
  folder (at most 5 are kept). The program starts with defaults, and the window shows a notice
  naming the backup. A file that cannot be opened at all is left exactly where it is, and nothing is
  saved in that session.

The place, the kind of file and its contents are the maintainer's decisions of 2026-12-10; the details of the format are a working choice made when the store was built. See [ADR-0102](../decisions/adr/0102-save-the-session-in-one-small-text-file.md) (accepted, with parts that are working choices) and, for the damaged file, [ADR-0110](../decisions/adr/0110-keep-an-unreadable-settings-file-as-a-backup.md) (also accepted, with parts that are working choices).

Divider and column sizes are part of these settings; how the window uses them is on
[Interface layer](ui-gpui.md#dividers-and-sizes).

## Two copies of the program

Nothing stops two copies of gitMedussa from running at once; the code has no single-instance
check. Each copy's temporary file is named after its process and a counter, so two copies never
share one. Each copy writes the whole file from its own state, so when two copies save, the file ends with the text of the one that renamed last. The code's
documentation calls this "last writer wins". A test checks that two programs saving in turn never leave a torn file. The code handles one case explicitly. A copy that found the file had to be moved aside, and then found it already
gone (most likely moved by another copy started at the same moment), writes nothing for the rest
of its run. It never overwrites the other copy's new file.

## Limits and open questions

- **Disk full or a read-only folder.** What the user sees when a write fails this way was not
  examined for this page.
- **Two copies** overwrite each other's choices, last writer wins, as above.
- **A downgrade** to 0.5.0 drops the 0.5.1 sizes at its next save.
- **Windows.** See the [overview's limits](overview.md#limits-and-open-questions) for what has been tried on Windows. Specific here: the file's place and the sharing-violation retries.