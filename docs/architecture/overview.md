# Architecture overview

This section explains how gitMedussa is built, for an engineer who has not seen the code. This page gives the principles, the big picture, what happens when a repository is opened, and a map of the other pages, which go from here into the detail.

gitMedussa 0.5.1 is a desktop Git client for macOS on Apple Silicon and Windows on x64 and ARM64. It shows a repository's history as a commit graph, with commit details, diffs, file history and blame. In 0.5.1 it is **read-only**: it never changes a repository.

<!-- picture: overview | The main window with a repository of many branches open: left panel, the graph with branch labels and many lanes, commit details panel on the right | alt: gitMedussa's main window showing a commit graph with many branches, the left panel of branches and the commit details panel | caption: The main window: the graph, the branches panel and a commit's details -->

## Principles

The project's priorities, in order, shape every choice on these pages:

1. **Speed and low memory**, at the scale of about 100,000 commits and hundreds of branches. Gates are checked on the maintainer's Mac at the end of each iteration: first rows on screen under 350 ms after launch, idle memory under 120 MB, and under 10 % memory growth over five minutes of scrolling. The maintainer lifted the first two limits on 2026-12-10; see [Performance](../performance/gates.md).
2. **A careful look and feel.** The interface is drawn by the GPU, with the graph and diffs painted directly.
3. **One codebase for both systems**, when it costs no speed.

From these follow a few rules that recur on every page:

- **The installed Git does the Git work.** gitMedussa has no Git library and bundles no Git. Every Git operation is a run of the `git` program, through one engine that builds each command from a closed list and keeps a repository's configuration from starting programs.
- **Work proportional to the screen, not to the repository.** The history is held compactly; everything derived from it (lanes, text, diff rows, blame lines) is computed for the rows in view.
- **Nothing slow on the main thread.** Git runs and heavy computation happen on worker threads; results come back as messages; the main thread only applies them and draws.
- **Stale work is cancelled, not waited for.** Every background job can be superseded by a newer request.
- **Bounds where growth would hurt.** Caches, read buffers, the fields of the history and blame parsers, and the number of concurrent Git runs have stated limits. Some channels are unbounded on purpose, and some short Git outputs are read whole; [Threads and tasks](threads-and-tasks.md) and [How Git is run](git-process.md) say which.
- **The code is test-first**, including the interface, with a recorded exception for what GPUI's test platform cannot observe.

## The big picture

![Threads, crates and Git child processes of gitMedussa](../assets/diagrams/architecture-light.svg#only-light)
![Threads, crates and Git child processes of gitMedussa](../assets/diagrams/architecture-dark.svg#only-dark)

The picture shows the one gitMedussa process and what lies around it. On the left is GPUI's **main thread**, in the application crate `gitmedussa`: the window, its views, the commit store and the lane layout, and the painting. In the middle are the **worker threads** of the library crate `gitmedussa-core`: the history loader and its refs thread, the details worker with its file and compute threads, the ahead and behind counter, the file history and File view workers, and the small helpers of each Git run; below them, GPUI's **background executor** for short blocking jobs and the **watcher**. On the right are the **`git` child processes**: most are one-shot or streamed runs, and a few `cat-file` processes stay alive to answer object requests quickly. At the bottom is the **disk**: the settings file, the only file gitMedussa writes, and the repository, which only Git reads.

The code is three crates ([Crates and dependencies](crates.md)): `gitmedussa-core` has everything that is not drawing and no dependency on GPUI; `gitmedussa` is the window and the binary; `gitmedussa-testrepo` generates test repositories and is never shipped.

## What happens when you open a repository

This is the path from double-clicking gitMedussa, with a repository open in the last session, to a full graph. The times are from the official 0.5.1 benchmark on the maintainer's M1 Pro with the 100,000-commit synthetic repository, warm start, medians of one official run.

1. **The process starts** and reaches `main` after 6.6 ms.
2. **The settings file is read** ([Settings and state](settings-and-state.md)). It names the tabs of the last session and which one was active.
3. **The active tab's load starts, before the window exists.** `Session::start` launches the `gitmedussa-loader` thread and returns at once. Other restored tabs load when first shown ([Loading the history](loading-history.md)).
4. **The loader checks Git and opens the repository**: `git --version` against the minimum of 2.31.0, then one `git rev-parse` that finds the git dir and work tree and refuses a repository Git does not trust. Every later run is pinned to that repository ([How Git is run](git-process.md)).
5. **The watcher starts** on the loader thread, before any read, so no change on disk can fall between the read and the watch ([Watcher and automatic refresh](watcher.md)).
6. **`git log` streams the history**, with the refs listed by `git for-each-ref` on a second thread in parallel. Stashes are read from the reflog file without a Git run and become extra starting points.
7. **Meanwhile GPUI starts** on the main thread, binds the keys and opens the window. Its first frame is presented 216.9 ms after launch (210.3 ms after `main`).
8. **The first 64 commits arrive as one compact batch** over a channel. The main thread appends them to the commit store and pushes each into the incremental lane layout ([Graph layout](graph-layout.md)).
9. **The first rows are on screen 217.5 ms after launch** (worst of 10 runs: 242 ms). Only the rows in view are laid out and painted ([Interface layer](ui-gpui.md)).
10. **The rest of the history arrives in batches of 4,096** and is drawn as it comes; the refs become branch and tag labels as soon as they are known; `Finished` ends the load. From then on, the watcher and the automatic refresh keep the view current, and selecting a commit starts the details worker ([Diffs](diff.md)).

The [Loading the history](loading-history.md) page draws this as a timeline and a sequence diagram.

## Page map

| Page | Read it for |
|---|---|
| [Crates and dependencies](crates.md) | The three crates, their modules, the rules between them, every external dependency and the release profile |
| [Threads and tasks](threads-and-tasks.md) | Every thread, how results reach the main thread, cancellation and generations, back-pressure, what must never block |
| [How Git is run](git-process.md) | Finding Git, the options and environment of every run, a table of every Git invocation, long-lived and one-shot processes, safety, silence and cleanup |
| [Loading the history](loading-history.md) | The loader, the event protocol, the commit store, stashes, the first quarter second, refresh comparisons, commit search |
| [Graph layout](graph-layout.md) | The lane rules with worked examples, the encoding and checkpoints, painting the graph |
| [Diffs](diff.md) | From a click to painted rows, the diff engine, the limits, the Diff view |
| [File history and blame](history-and-blame.md) | The two `git log` runs of a file's history, following moves, the File view and the blame run |
| [Watcher and automatic refresh](watcher.md) | The file watcher on each system, event classes, when and what a refresh reads |
| [Settings and state](settings-and-state.md) | What is remembered, when it is read and written, damaged and newer files |
| [Memory](memory.md) | The 0.5.1 memory figures and the techniques that keep memory proportional to the screen |
| [Interface layer (GPUI)](ui-gpui.md) | Why GPUI, the pin, entities and views, long lists, custom painting, keys and actions, testing |

The reasons behind the larger choices are in the [decision records](../decisions/index.md). The [Performance](../performance/overview.md) section has every benchmark result and how it is measured.
