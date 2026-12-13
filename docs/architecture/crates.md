# Crates and dependencies

This page describes the Cargo workspace of gitMedussa 0.5.1: the three crates, what each one owns, the rules that keep them apart, their main modules, and the external crates the product depends on and why. It is written for an engineer who wants to find their way around the source.

## The workspace at a glance

The workspace is defined in the root [`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml). Every crate in `crates/` is a member; the `spikes/` folder is excluded on purpose (it holds frozen probe code with its own lock files, which may be read but is never copied into the product).

| Crate | Kind | Shipped | Owns |
|---|---|---|---|
| `gitmedussa-core` | library | yes, linked into the program | Everything that is not drawing: the Git engine, history loading and the commit store, lane layout, commit details and diffs, working-tree status, the file watcher and refresh planning, file history, blame, fuzzy matching, the settings file |
| `gitmedussa` | library plus the binary `gitmedussa` | yes | The window and every view, built on GPUI: tabs, toolbar, panels, the graph, the diff view, the file history screen, the finder, the About card, session restore, and the benchmark modes |
| `gitmedussa-testrepo` | library plus a binary | no | A generator of real Git repositories with a deterministic synthetic history, used by tests and by the speed benchmark |

The version lives in one place, `[workspace.package] version = "0.5.1"`, and every crate inherits it, together with the licence (`GPL-3.0-only`) and `publish = false`.

```mermaid
flowchart LR
    app["gitmedussa (application)"]
    core["gitmedussa-core (library, no UI)"]
    testrepo["gitmedussa-testrepo (not shipped)"]
    gpui["gpui and gpui_platform (Zed, pinned commit)"]
    futures["futures 0.3"]
    imara["gix-imara-diff 0.3.4"]
    md5["md-5 0.10.6"]
    nucleo["nucleo-matcher 0.3.1"]
    winsys["windows-sys 0.61.2 (Windows only)"]
    rwh["raw-window-handle 0.6 (Windows only)"]
    embed["embed-resource 3 (build, Windows resources)"]
    app --> core
    app --> gpui
    app --> futures
    app --> winsys
    app --> rwh
    core --> imara
    core --> md5
    core --> nucleo
    core --> winsys
    app -. "build-dependency" .-> embed
    app -. "dev-dependency" .-> testrepo
    core -. "dev-dependency" .-> testrepo
```

The arrows are direct dependencies from the crate manifests ([`crates/gitmedussa/Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/Cargo.toml), [`crates/gitmedussa-core/Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/Cargo.toml), [`crates/gitmedussa-testrepo/Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-testrepo/Cargo.toml)). Dashed arrows are test-only or build-time. Features the tests turn on are not drawn. The lock file holds 634 packages in all, almost all of them brought in by GPUI.

## The rules that keep the crates apart

- **The core has no UI dependency.** `gitmedussa-core` does not depend on GPUI or any windowing crate. Its public types are plain data (`ObjectId`, `CommitView`, `GitRef`, `GraphRow`, `LoadEvent`, `Error`), and its work happens on its own threads, which hand results to a caller-supplied closure (a "sink"). The application decides how those results reach the window. This is why the loader can start before the window exists, and why most of the core is tested without a window.
- **Only the core starts Git.** Every `git` process is started by one function in [`git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs), from a closed list of typed runs (see [How Git is run](git-process.md)). The application crate never builds a command line.
- **The core names few third-party crates.** Three libraries plus `windows-sys` on Windows. The fuzzy matcher's crate is named only inside the `fuzzy` module, so it can be replaced without touching the rest.
- **The application owns all GPUI code.** Views, entities, actions and painting live in `gitmedussa`. Pure parts of the interface (column widths, row geometry, divider arithmetic, settings mapping) are written as plain functions inside the application crate and tested without a window.
- **The test generator is never shipped.** `gitmedussa-testrepo` appears only as a dev-dependency.

## The core crate: `gitmedussa-core`

The modules below are under [`crates/gitmedussa-core/src/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src). Each has module documentation at the top of its file, which is the most detailed description of it.

| Module | What it does | Read more |
|---|---|---|
| `lib.rs`, `version.rs` | Product identity (`PRODUCT_NAME`), the version, re-exports | |
| `oid.rs`, `commit.rs`, `refs.rs`, `graph.rs`, `event.rs`, `error.rs` | Shared types: 20-byte `ObjectId`, borrowed `CommitView`, `GitRef`, `GraphRow` and `Edge`, `LoadEvent`, user-facing `Error` | [Loading the history](loading-history.md) |
| `git/` | The Git engine: finding `git`, the version check, opening a repository, the typed runs, streams, the long-lived object readers, process groups and job objects, the silence watchdog | [How Git is run](git-process.md) |
| `load/` | The history loader: the loader and refs threads, the `git log` record parser, the stash reading | [Loading the history](loading-history.md) |
| `store/` | `CommitTable`, the compact commit store; `CommitBatch`; labels per row; commit search | [Loading the history](loading-history.md) |
| `layout/` | `LaneLayout`, the incremental lane layout, and a checker for its contract | [Graph layout](graph-layout.md) |
| `commit_object.rs`, `changes.rs`, `file_list.rs` | Parsing a commit object; the changed-files run (`diff-tree`); the path and tree listing | [Diffs](diff.md) |
| `details/` | The details worker: commit details, changed files, file contents for diffs, the compute thread, the cache | [Diffs](diff.md) |
| `diff/` | The diff engine: bytes in, diff out (line diff, word marks, the three layouts, limits, binary detection, MD5) | [Diffs](diff.md) |
| `work_tree/` | Working-tree status, safe reads of files on disk, line-ending conversion, attributes, ignored folders, the in-progress operation markers | [Diffs](diff.md), [Watcher](watcher.md) |
| `stash.rs` | The stashes: entries of the `refs/stash` reflog, their helper commits and files | [Loading the history](loading-history.md) |
| `panel/` | The left panel's model: rows, folds, filter, remotes, ahead and behind counts | [Threads and tasks](threads-and-tasks.md) |
| `watch/` | The file watcher: FSEvents on macOS, `ReadDirectoryChangesW` on Windows, path classification, coalescing | [Watcher](watcher.md) |
| `refresh/` | Pure refresh planning: which reads a refresh makes, when one starts, the platform's window rule | [Watcher](watcher.md) |
| `file_log/` | A file's history: two `git log` runs, the parser, a reader thread with a bounded channel | [File history and blame](history-and-blame.md) |
| `blame/` | `git blame --incremental`: the run, the parser, `BlameModel`, file text for the File view | [File history and blame](history-and-blame.md) |
| `fuzzy.rs` | Fuzzy scoring and ranking for the finder, over `nucleo-matcher` | [Interface layer](ui-gpui.md) |
| `settings/` | The settings file: data model, text format, escaping, atomic writes, backups | [Settings and state](settings-and-state.md) |

## The application crate: `gitmedussa`

The modules below are under [`crates/gitmedussa/src/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src). `main.rs` only calls `gitmedussa::run`; `lib.rs` holds `run` and `launch`, the program's start-up (see [Overview](overview.md)).

| Module | What it does |
|---|---|
| `main_window.rs`, `main_window/` | `MainView`, the root view of the window: tabs, actions and key bindings, the menus, session saving, the slots for the finder, the About card, the file history screen and the right-click menu |
| `page.rs` | `RepositoryPage`: everything of one open repository (one per tab), with its `PageId` |
| `shell/` | The window's frame: tab bar, toolbar, search box, left panel, right panel (commit details, uncommitted changes, stash details), the shared divider, text input, status bar, welcome screen, messages |
| `graph/` | The commit graph view: the loader session, the drain task, row text, geometry and painting, the snake head and stash head, columns, scrollbar, the one-column graph, the automatic refresh wiring |
| `diff/` | The diff view: the document model, rows of the three layouts, the painted body, scrolling, the panels for binary and too-large files |
| `history/` | The file history screen and its File view with the blame gutter |
| `finder/`, `overlay/` | The fuzzy finder and command palette, and the overlay layer that also carries the About card and the right-click menu |
| `session/` | Pure rules for restoring and saving tabs, recents and view choices |
| `refresh/` | The window side of the watcher: the handoff that starts a watcher when a load opens the repository |
| `about.rs`, `logo.rs`, `version.rs` | The About card, the logo painted as paths, the version text |
| `title_bar.rs` | Windows only: forces the native title bar dark (see [Interface layer](ui-gpui.md)) |
| `theme.rs` | Colours |
| `cli.rs`, `bench/` | Command-line parsing and the benchmark modes, which are compiled into the shipped binary and run only with `--bench` |

## External dependencies and why each is there

Only a handful of crates are named by the product's own manifests. Everything else in the lock file arrives through GPUI.

| Crate | Used by | Why |
|---|---|---|
| `gpui`, `gpui_platform` | application | Zed's GPU-drawn interface library, chosen by the maintainer after a probe comparison with Slint in which neither toolkit passed every mark (see [Interface layer](ui-gpui.md)). `gpui_platform` is built with the `font-kit` feature everywhere and `runtime_shaders` on macOS |
| `futures` 0.3 | application | The unbounded and bounded channels that carry results from worker threads to the main thread, and `StreamExt`. The drain tasks use `std::future::poll_fn` |
| `gix-imara-diff` 0.3.4 | core | The line diff (histogram, Myers above 100,000 lines). gitoxide's maintained copy of `imara-diff`, chosen because `imara-diff` 0.2.0 takes quadratic time on repeated lines |
| `md-5` 0.10.6 | core | The MD5 of a binary file, computed only when the user clicks "Compute MD5" |
| `nucleo-matcher` 0.3.1 | core | Fuzzy scoring for the finder: the scoring part of the Helix editor's matcher, without the high-level `nucleo` crate and without a rayon thread pool |
| `windows-sys` 0.61.2 | core and application, Windows only | Declarations for the file watcher (`ReadDirectoryChangesW` and its overlapped I/O) and for `DwmSetWindowAttribute`, the dark title bar call |
| `raw-window-handle` 0.6 | application, Windows only | To get the window's `HWND` from GPUI for the title bar call |
| `embed-resource` 3 | application, build time | Embeds the icon and version information in the Windows executable |

<!-- decision: Diff engine (Decided table) -->
<!-- decision: Decision of 2026-12-10 (iteration 4, package 8): the finder's matcher -->
The reasons for the diff library and the matcher are recorded as decisions; see the [decision records](../decisions/index.md).

Some system calls are declared by hand rather than through a bindings crate: the three process-group or job-object calls of the Git engine on each system ([`git/tree.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/tree.rs)), and the FSEvents, CoreFoundation and libdispatch functions of the macOS watcher. `unsafe` code appears in four product files: `title_bar.rs`, `watch/macos.rs`, `watch/windows.rs` and `git/tree.rs`.

## The pinned GPUI revision

GPUI is not published on crates.io in a form the project uses; it comes straight from the Zed repository at one commit:

```toml
gpui = { git = "https://github.com/zed-industries/zed", rev = "0b8d056a5f11bb26f25ab3370523102612b20d84" }
gpui_platform = { git = "https://github.com/zed-industries/zed", rev = "0b8d056a5f11bb26f25ab3370523102612b20d84", features = ["font-kit"] }
```

A Git dependency does not inherit the `[patch.crates-io]` entries of the Zed workspace, so the root manifest repeats the two that GPUI's dependency graph needs (`async-task` and `calloop`, each from a Git commit). What the pin means in practice, and why it moved on 2026-12-10, is on the [Interface layer](ui-gpui.md) page.

## The release profile

The release profile in the root `Cargo.toml` trades build time for speed and size:

| Setting | Value | Effect |
|---|---|---|
| `opt-level` | 3 | Full optimisation; speed outranks size in this project |
| `lto` | `"fat"` | Whole-program optimisation across GPUI and the product's crates |
| `codegen-units` | 1 | Lets the optimiser inline across a whole crate |
| `panic` | `"abort"` | No unwinding tables; a panic anywhere, including a background thread, ends the process |
| `strip` | `"symbols"` | Smaller binary |
| `debug` | `false` | No debug information |

The Windows C runtime is linked statically (`.cargo/config.toml`), and CI checks that the executable imports no Visual C++ runtime.

## Where the tests live

Unit tests sit beside the code. Integration tests are in `crates/gitmedussa-core/tests/` (real `git` in temporary repositories, plus a fake `git` built as the example `fake-git` for failures real Git cannot produce on demand) and in `crates/gitmedussa/tests/` (GPUI's test platform with `#[gpui::test]`). How the tests are organised and run is on the [testing page](../development/testing.md).
