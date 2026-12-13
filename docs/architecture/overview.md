# Architecture overview

This section explains how gitMedussa is built, for an engineer who has not seen the code. It is
written for version 0.5.1. This page gives the idea in a few sentences, the words the project
uses, the principles, the big picture and a map of the other pages.

gitMedussa 0.5.1 is a desktop Git client for macOS on Apple Silicon and Windows on x64 and ARM64.
It shows a repository's history as a commit graph, with commit details, diffs, file history and
blame. In 0.5.1 it is **read-only**: it never changes a repository. The first milestone is
read-only by decision, and the interface draws its write controls dimmed, with nothing behind them.

<!-- picture: overview | The main window with a repository of many branches open: left panel, the graph with branch labels and many lanes, commit details panel on the right | alt: gitMedussa's main window showing a commit graph with many branches, the left panel of branches and the commit details panel | caption: The main window: the graph, the branches panel and a commit's details -->

## How it works, in five sentences

1. gitMedussa is one native process built on GPUI, the Zed editor's GPU-drawn interface library:
   its main thread owns the window, the commit store and the lane layout and draws only the rows in
   view, while named worker threads do the slow work.
2. Every Git operation is a run of the installed `git` as a child process, mostly one-shot or
   streamed, with a few `cat-file` processes kept alive to answer single-object reads.
3. Opening a repository starts a loader thread that streams `git log` and parses it into compact
batches. The loader sends the batches over a channel to the main thread, which appends them to the
store and lays out their lanes as they arrive.
4. A file watcher on the repository's folders triggers small refreshes when files, refs or the
   index change.
5. The only state on disk is the settings file (with its temporary file and backups), and the
   repository is only read, by Git.

## Words this documentation uses

**The maintainer** is the project's owner and lead, who makes its decisions; the decision records
name who decided what. **The reference machine** is the maintainer's MacBook Pro with an Apple M1
Pro (16 GB, macOS 27.2.1, a 120 Hz display). **The benchmark** is the project's speed and memory
measurement, run on the reference machine at the end of each iteration on a synthetic repository
of 100,000 commits with 400 local branches. It has three pass-or-fail **gates**: first rows drawn
under 350 ms after launch, idle memory under 120 MB, and memory growth under 10 % over five
minutes of scrolling. The benchmark measures only *warm starts*, where a launch just before has put the
program and the repository in the system's file cache. It runs on one machine and has no Windows
figures; the [Performance](../performance/overview.md) part has the method and every result.
**Version 0.5.1** is the current release, a pre-release published after the fix round of
iteration 5. An **iteration** is a planned stretch of work that ends in a version; a **fix round**
follows it. Other terms are explained where they first appear and collected in the
[glossary](reference.md#glossary).

## Where to start reading

- **To understand the program as a whole**: this page, then [Threads and tasks](threads-and-tasks.md),
  [How Git is run](git-process.md) and [Loading the history](loading-history.md).
- **To change the graph**: [Loading the history](loading-history.md), [Graph layout](graph-layout.md)
  and [Interface layer (GPUI)](ui-gpui.md).
- **To change diffs, file history or blame**: [Diffs](diff.md), then
  [File history and blame](history-and-blame.md).
- **To judge safety**: [How Git is run](git-process.md), then the [Security](../security/threat-model.md)
  part.
- **To judge speed and memory**: [Memory](memory.md) and the [Performance](../performance/overview.md)
  part.
- **To look up a constant, a thread or a Git command**: the [reference](reference.md).

## Principles

The project's priorities, in order, shape every choice on these pages:

1. **Speed and low memory**, at the scale of about 100,000 commits and hundreds of branches. The
   three gates above are checked on the reference machine at the end of each iteration. On
   2026-12-10 the maintainer raised two of the limits: first rows from under 300 ms to under
   350 ms, and idle memory from under 100 MB to under 120 MB. Both still fail an iteration that
   misses them. See [Gates](../performance/gates.md).
2. **A careful look and feel.** The GPU draws the interface, with the graph and diffs painted
   directly.
3. **One codebase for both systems**, when it costs no speed.

From these follow a few rules that recur on every page:

- **Work proportional to the screen, not to the repository.** The history is held compactly.
  Everything derived from it (lanes, text, diff rows, blame lines) is computed for the rows in view.
- **The installed Git does the Git work.** gitMedussa has no Git library and bundles no Git. One
  engine starts every run from a closed list and keeps a repository's configuration from starting
  programs.
- **Git never runs on the main thread, and nothing there grows with the repository unbounded.**
  The main thread does run some bounded work: commit search in slices of about half a millisecond
  a frame, the finder's matching, diff layouts up to 40,000 lines, and the lane layout of each
  arriving row. [Threads and tasks](threads-and-tasks.md#what-runs-on-the-main-thread) gives each
  cost and its source.
- **Stale work is cancelled, not waited for.** A newer request can supersede every background job.
- **Bounds where growth would hurt.** Caches, read buffers, the fields of the history and blame
  parsers, and the number of concurrent Git runs have stated limits. Some channels are unbounded on
  purpose, and some short Git outputs are read whole; [Threads and tasks](threads-and-tasks.md) and
  [How Git is run](git-process.md) say which.
- **The code is test-first**, including the interface, with a recorded exception for what GPUI's
  test platform cannot observe.

## The big picture

![Threads, crates and Git child processes of gitMedussa](../assets/diagrams/architecture-light.svg#only-light)
![Threads, crates and Git child processes of gitMedussa](../assets/diagrams/architecture-dark.svg#only-dark)

On the left, GPUI's main thread holds the window, its views, the commit store and the lane layout,
and paints. In the middle are the named worker threads, most of them in the library crate, with
GPUI's background executor and the watcher below them; on the right are the `git` child processes.
At the bottom, the disk holds the repository, which only Git reads, and the settings file, which
only gitMedussa writes.

The code is three crates ([Crates and dependencies](crates.md)): `gitmedussa-core` has everything
that is not drawing and no dependency on GPUI; `gitmedussa` is the window and the binary;
`gitmedussa-testrepo` generates test repositories and is never shipped.

## What happens when you open a repository

This is the path from starting gitMedussa, with a repository open in the last session, to a full
graph.

1. **The process starts** and reads the settings file, which names the tabs of the last session and
   the active one ([Settings and state](settings-and-state.md)).
2. **The active tab's load starts, before the window exists**, on a loader thread. Other restored
   tabs load when first shown ([Loading the history](loading-history.md)).
3. **The loader checks Git and opens the repository**: `git --version` against the minimum of
   2.31.0, then one `git rev-parse` that finds the git dir and work tree and refuses a repository
   Git does not trust. Every later run is pinned to that repository ([How Git is run](git-process.md)).
4. **The watcher starts** on the loader thread, before any read, so no change on disk can fall
   between the read and the watch ([Watcher and automatic refresh](watcher.md)).
5. **`git log` streams the history**, while a second thread lists the refs. In a repository that uses the files ref format, stashes are read from the reflog file without a
   Git run; they become extra starting points.
6. **Meanwhile GPUI starts** on the main thread, binds the keys and opens the window.
7. **The first 64 commits arrive as one compact batch** over a channel. The main thread appends
   them to the commit store and lays out their lanes ([Graph layout](graph-layout.md)).
8. **The first rows are drawn.** Only the rows in view are laid out and painted
   ([Interface layer](ui-gpui.md)).
9. **The rest of the history arrives in batches of 4,096** and is drawn as it comes. The refs
   become branch and tag labels as soon as they are known. From then on, the watcher keeps the view
   current, and selecting a commit starts the details worker ([Diffs](diff.md)).

On the reference machine, with the 100,000-commit benchmark repository, the first rows are on
screen about 217 ms after launch (median of 10 warm launches in the 0.5.1 run). The timeline of
those 217 ms, and where the window and the loader each spend them, is on
[Loading the history](loading-history.md#the-first-quarter-second).

## Page map

| Page | Read it for |
|---|---|
| [Crates and dependencies](crates.md) | The three crates, the rules between them, every external dependency, the GPUI pin |
| [Threads and tasks](threads-and-tasks.md) | What runs where, how results reach the main thread, cancellation and generations, back-pressure, what must never block |
| [How Git is run](git-process.md) | Typed runs, pinning a repository, long-lived and one-shot processes, what is never run, silence and cleanup |
| [Loading the history](loading-history.md) | The loader, the event protocol, the commit store, the first quarter second, stashes, refresh comparisons, commit search |
| [Graph layout](graph-layout.md) | The lane rules with worked examples, the encoding and checkpoints, painting the graph |
| [Diffs](diff.md) | From a click to painted rows, the diff engine, the limits, the Diff view |
| [File history and blame](history-and-blame.md) | The two `git log` runs of a file's history, following moves, the File view and the blame run |
| [Watcher and automatic refresh](watcher.md) | The file watcher on each system, event classes, when and what a refresh reads |
| [Settings and state](settings-and-state.md) | What is remembered, when it is read and written, damaged and newer files |
| [Memory](memory.md) | The 0.5.1 memory figures, what is and is not known about them, and the techniques that keep memory low |
| [Interface layer (GPUI)](ui-gpui.md) | GPUI in brief, why it was chosen, the pin, the views, long lists, custom painting, keys, testing |
| [Reference](reference.md) | Every thread, Git run, module, constant and limit, and a glossary |

The reasons behind the larger choices are in the [decision records](../decisions/index.md).

## Limits and open questions

- **Windows.** CI builds and tests every change for Windows x64 and ARM64. By hand, the project's records show these Windows trials. The iteration 1 build installed and
  started on Windows ARM64, on a machine with no Git. On 2026-12-10 the maintainer opened a real repository with an earlier
  build. On 2026-12-11 the maintainer tried 0.4.1 (search and tab names worked), and on 2026-12-12
  saw the dark title bar of 0.5.0. Nothing else of 0.5.0 or 0.5.1 has been tried on Windows, and there are
  no Windows measurements. The Windows paths on these pages are read from the code and exercised by CI only; each
  page's limits name what is specific to its subject.
- **One machine, synthetic data.** Every figure on these pages comes from the reference machine,
  mostly with synthetic repositories. Cold starts are not measured.
- **Frame timing.** The toolkit probe missed its frame-timing mark (85.96 to 88.83 % of scroll
  frames on time against 95 %). In the 0.5.1 scroll run, the median frame was 8.3 ms and the 99th
  percentile 10.8 ms, against the 8.33 ms of one frame at 120 Hz. Of the 35,849 frames, 55.8 % were over 8.33 ms and 0.1 % over 16.67 ms. Frame timing is not one of the gates, and these pages draw no
  conclusion from those figures. See [Results](../performance/results.md#frame-times-while-scrolling).
- **A pinned GPUI.** The interface depends on one commit of a library that its authors publish for
  their own editor. Moving the pin can change the interface code; see [Interface layer](ui-gpui.md#the-pin).
- **The default window is compact.** At the default window width of 1280 points and the default
  panel widths, the graph uses its compact layout. Whether that is intended is an open question
  for the maintainer ([Interface layer](ui-gpui.md#wide-and-compact-layout)).
