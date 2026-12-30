# Crates and dependencies

This page describes the Cargo workspace of gitMedussa 0.5.1: the three crates, the rules that keep
them apart, and the external crates with the reason for each. The idea: the core knows nothing of
the window, and only the core starts Git. So the history load can start before the window exists,
and most of the program is tested without one.

## The workspace at a glance

The workspace is defined in the root [`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml).
Every crate in `crates/` is a member. The `spikes/` folder is excluded on purpose: it holds frozen
probe code with its own lock files, which may be read but is never copied into the product.

| Crate | Kind | Shipped | Owns |
|---|---|---|---|
| `gitmedussa-core` | library | yes, linked into the program | Everything that is not drawing: the Git engine, history loading and the commit store, lane layout, commit details and diffs, working-tree status, the file watcher and refresh planning, file history, blame, fuzzy matching, the settings file |
| `gitmedussa` | library plus the binary `gitmedussa` | yes | The window and every view, built on GPUI: tabs, toolbar, panels, the graph, the diff view, the file history screen, the finder, the About card, session restore, and the benchmark modes |
| `gitmedussa-testrepo` | library plus a binary | no | A generator of real Git repositories with a deterministic synthetic history, used by tests and by the speed benchmark |

The version lives in one place, `[workspace.package] version = "0.5.1"`, and every crate inherits
it, together with the licence (`GPL-3.0-only`) and `publish = false`.

```mermaid
flowchart LR
    app["gitmedussa (application)"]
    core["gitmedussa-core (library, no UI)"]
    testrepo["gitmedussa-testrepo (not shipped)"]
    gpui["gpui and gpui_platform (Zed, pinned commit)"]
    futures["futures 0.3"]
    imara["gix-imara-diff 0.3.4"]
    md5["md-5 0.11.0"]
    nucleo["nucleo-matcher 0.3.1"]
    winsys["windows-sys 0.61.2 (Windows only)"]
    rwh["raw-window-handle 0.6 (Windows only)"]
    objc["objc2-app-kit and objc2-foundation 0.3.2 (macOS only)"]
    embed["embed-resource 3 (build, Windows resources)"]
    app --> core
    app --> gpui
    app --> futures
    app --> winsys
    app --> rwh
    app --> objc
    core --> imara
    core --> md5
    core --> nucleo
    core --> winsys
    app -. "build-dependency" .-> embed
    app -. "dev-dependency" .-> testrepo
    core -. "dev-dependency" .-> testrepo
```

The arrows are direct dependencies from the crate manifests ([`crates/gitmedussa/Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/Cargo.toml),
[`crates/gitmedussa-core/Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/Cargo.toml),
[`crates/gitmedussa-testrepo/Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-testrepo/Cargo.toml)).
Dashed arrows are test-only or build-time. Features the tests turn on are not drawn. The lock file
holds 526 packages in all, almost all of them brought in by GPUI.

## Why three crates

The split follows one line: what draws, and what does not. The core can be built and tested with
no window, no GPU and no GPUI, so its tests are fast and run the real `git` in temporary
repositories. The application crate holds every GPUI type, and moving the GPUI pin touches only
it. The generator is a crate of its own so that neither shipped crate carries its code. The cost of
the split is a boundary to keep: the core cannot call into a view, so every result crosses back as
a message (see [Threads and tasks](threads-and-tasks.md)).

## The rules that keep the crates apart

- **The core has no UI dependency.** `gitmedussa-core` does not depend on GPUI or any windowing
  crate. Its public types are plain data (`ObjectId`, `CommitView`, `GitRef`, `GraphRow`,
  `LoadEvent`, `Error`). Its work happens on threads it starts, which hand results to a closure the
  caller supplies (a *sink*). The application decides how those results reach the window.
- **Only the core starts Git.** Every `git` process is started by one function in
  [`git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs),
  from a closed list of typed runs (see [How Git is run](git-process.md)). The application crate
  never builds a command line. It does start some threads of its own, for the file history screen,
  which call the core for their Git work.
- **The core names few third-party crates.** Three libraries plus `windows-sys` on Windows. The
  fuzzy matcher's crate is named only inside the `fuzzy` module, so it can be replaced without
  touching the rest.
- **The application owns all GPUI code.** Views, entities, actions and painting live in
  `gitmedussa`. Pure parts of the interface (column widths, row geometry, divider arithmetic,
  settings mapping) are written as plain functions inside the application crate and tested without
  a window.
- **The test generator is never shipped.** `gitmedussa-testrepo` appears only as a dev-dependency.

The modules of each crate, with what each does and which page explains it, are listed in the
[reference](reference.md#modules). Each module also has documentation at the top of its file, the
most detailed description of it.

## External dependencies and why each is there

Only a handful of crates are named by the product's own manifests. Everything else in the lock
file arrives through GPUI.

| Crate | Used by | Why |
|---|---|---|
| `gpui`, `gpui_platform` | application | Zed's GPU-drawn interface library, chosen by the maintainer after a probe comparison with Slint in which neither toolkit passed every mark (see [Interface layer](ui-gpui.md)). Both are built without their default features; `gpui_platform` has the `font-kit` feature everywhere and `runtime_shaders` on macOS |
| `futures` 0.3 | application | The unbounded and bounded channels that carry results from worker threads to the main thread, and `StreamExt`. The drain tasks use `std::future::poll_fn` |
| `gix-imara-diff` 0.3.4 | core | The line diff (histogram, Myers above 100,000 lines). gitoxide's maintained copy of `imara-diff`, chosen because `imara-diff` 0.2.0 takes quadratic time on repeated lines |
| `md-5` 0.11.0 | core | The MD5 of a binary file, computed only when the user clicks "Compute MD5". The version is the one in GPUI's own lock file; GPUI uses it for a feature that is off here, so in this build only the core uses it |
| `nucleo-matcher` 0.3.1 | core | Fuzzy scoring for the finder: the scoring part of the Helix editor's matcher, without the high-level `nucleo` crate and without a rayon thread pool |
| `windows-sys` 0.61.2 | core and application, Windows only | Declarations for the file watcher (`ReadDirectoryChangesW` and its overlapped I/O), for `DwmSetWindowAttribute`, the dark title bar call, and for the size of the window's frame (`AdjustWindowRectExForDpi`, `GetDpiForMonitor`, `RtlGetVersion`). Held at 0.61.2 to match GPUI, not at the latest version. GPUI's own lock file has both 0.61.2 and 0.101.0, and so has this one: only the Windows test build compiles 0.101.0 (through `env_logger`, which GPUI's test support brings); no shipped program does |
| `raw-window-handle` 0.6 | application, Windows only | To get the window's `HWND` from GPUI for the title bar call |
| `objc2-app-kit`, `objc2-foundation` 0.3.2 | application, macOS only | To ask AppKit how high the native title bar is (`NSWindow frameRectForContentRect:styleMask:`), so that the window opens with its content at the right size. The versions are those GPUI brings |
| `embed-resource` 3 | application, build time | Embeds the icon and version information in the Windows executable |

The reasons for the diff library and the matcher are recorded as decisions: [ADR-0044](../decisions/adr/0044-compute-line-diffs-in-rust.md) (line diffs computed in Rust), [ADR-0053](../decisions/adr/0053-use-gix-imara-diff.md) (the diff crates; a working choice, not confirmed) and [ADR-0103](../decisions/adr/0103-use-nucleo-matcher-without-rayon.md) (the finder's matcher).

Some system calls are declared by hand rather than through a bindings crate: the three
process-group or job-object calls of the Git engine on each system
([`git/tree.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/tree.rs)),
and the FSEvents, CoreFoundation and libdispatch functions of the macOS watcher. `unsafe` code
appears in four product files: `title_bar.rs`, `watch/macos.rs`, `watch/windows.rs` and
`git/tree.rs`.

## The pinned GPUI revision

GPUI is a Git dependency on its own repository, `zed-industries/gpui`, with both crates at one
commit (before version 0.6.2 the pin was a commit of the Zed repository, where GPUI lived then):

```toml
gpui = { git = "https://github.com/zed-industries/gpui", rev = "8033604e6b36262fd4548998ff5d0091d824ff37", default-features = false }
gpui_platform = { git = "https://github.com/zed-industries/gpui", rev = "8033604e6b36262fd4548998ff5d0091d824ff37", default-features = false, features = ["font-kit"] }
```

The default features are off because they bring code the product does not use: raster images, and
the parts for Linux and the web. The root manifest needs no `[patch.crates-io]` entries: GPUI names
the fork of `async-task` it uses as a dependency of its own, and the patch of `calloop` in its
workspace concerns Linux only. What the pin means in practice, and when it moved, is on the
[Interface layer](ui-gpui.md#the-pin) page.

## Building for release

The release profile trades build time for speed: full optimisation, whole-program link-time
optimisation and one code-generation unit, with symbols stripped (the table is in the
[reference](reference.md#the-release-profile)). One setting changes behaviour: `panic = "abort"`.
A panic anywhere, including on a worker thread, ends the whole process at once, and no destructor
runs. The Windows C runtime is linked statically (`.cargo/config.toml`), and CI checks that the
executable imports no Visual C++ runtime.

## Where the tests live

Unit tests sit beside the code. Integration tests are in `crates/gitmedussa-core/tests/` (real
`git` in temporary repositories, plus a fake `git` built as the example `fake-git` for failures
real Git cannot produce on demand) and in `crates/gitmedussa/tests/` (GPUI's test platform with
`#[gpui::test]`). How the tests are organised and run is on the
[testing page](../development/testing.md).

## Limits and open questions

- **Windows.** See the [overview's limits](overview.md#limits-and-open-questions) for what has been tried on Windows. Specific here: the C runtime import check runs in CI only.
- **GPUI's weight.** Almost all of the 526 packages in the lock file come with GPUI. The build time
  and binary size this costs are not recorded on these pages.
- **The pin.** GPUI's interface still changes between commits. Every move of the pin is a piece of
  work, and the project depends on the `zed-industries/gpui` repository staying available.
- **Licences** of the dependencies against the product's `GPL-3.0-only` were not examined for this
  page; the Security part's page for dependencies is
  [releases and supply chain](../security/releases-and-supply-chain.md).
