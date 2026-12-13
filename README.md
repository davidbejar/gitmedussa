<p align="center">
  <img src="docs/design/logo/gitmedussa-mark.svg" alt="gitMedussa logo: a green Medusa face with five coloured snakes rising like branch lanes" width="160">
</p>

<h1 align="center">gitMedussa</h1>

<p align="center">
  <strong>See your whole Git history, instantly.</strong><br>
  A fast, light and beautiful Git client for macOS and Windows, built around a visual commit graph.
</p>

<p align="center">
  <img src="docs/design/screenshots/main-window.png" alt="The gitMedussa main window with three repository tabs (harbor, lantern and atlas): the branch list on the left, a coloured commit graph with branch labels and avatars in the middle, an Uncommitted changes row at the top of the graph, and the right panel collapsed to a thin Details strip" width="900">
</p>

<p align="center">
  <em>Version 0.5.0 (this picture was not retaken for 0.5.1), built from its source. Three synthetic sample repositories are open as tabs; the
  one shown has 20,000 commits and 60 branches. The start of the path in the status bar is covered.</em>
</p>

## What is gitMedussa?

Every project has a story: who changed what, on which branch, and when. Git keeps that story, but
it hides it behind a command line. gitMedussa draws it as a map. Branches run side by side as
coloured lanes, every commit has a face and a name, and one click shows what changed.

It is a desktop Git client for developers, reviewers and team leads who want to understand a
project's history at a glance. It is inspired by the early, free versions of GitKraken. It is free
forever, with no paid tier, it is open source, and it needs no account. It works with the Git you
already have and with the remotes and credentials you already use.

**Today it is a viewer.** It reads a repository and never changes it. Committing, branching and
pushing are designed but not built yet. See [What it does today](#what-it-does-today) and
[What is not here yet](#what-is-not-here-yet).

The technical details (architecture, security, goals, roadmap, benchmarks) are in the
[Documentation](#documentation) section at the end.

## Why it is worth a look

**Fast, and small.** Speed and low memory come before every feature. gitMedussa is written in Rust,
has no garbage collector and no browser engine, and draws its own interface on the graphics card with
[GPUI](docs/architecture/decisions.md). Each iteration is measured against fixed limits on a
synthetic repository of 100,000 commits and about 400 branches. The latest official run (the
version 0.5.1 build, 2026-12-13, a MacBook Pro with an M1 Pro chip and 16 GB):

| What is measured | Result | Limit |
|---|---|---|
| First rows of the graph, warm start | median 217 ms, worst of 10 launches 242 ms | under 350 ms |
| Memory when idle, with the repository open | median 78.4 MB | under 120 MB |
| Memory growth after five minutes of scrolling | 0.8 % | under 10 % |

Two more figures are recorded and not limited. On a file of 4,985 lines with 2,040 commits in its
history, the history list is complete after a median of 388 ms and the whole file is blamed after
1.2 s. Searching the 100,000 commits for a common word settles in about 160 ms.

How to read these figures:

- The first-rows and memory limits were raised from 300 ms and 100 MB on 2026-12-10.
- They come from one Mac and one synthetic repository. The product benchmark runs only on the
  maintainer's Mac; its figures are not Windows figures.
- The idle memory has two levels about 16 MB apart, from one launch to the next, because the window
  sometimes holds one more graphics buffer. The last four official runs read 78.5, 94.5,
  80.8 and 78.4 MB. See
  [idle memory is bimodal](docs/benchmarks/README.md#idle-memory-is-bimodal).
- The method, the machine, the dataset and every figure are in the
  [benchmark notes](docs/benchmarks/README.md) and in the
  [0.5.1 result](docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md).

**Beautiful is a feature, not a finish.** The look is designed first and approved before it is built:
a dark interface in the spirit of the early, much-loved Git clients, redrawn with its own palette,
type and icons. See the [design decisions](docs/design/decisions.md) and the
[design mockups](docs/design/mockup/README.md).

**One codebase for macOS and Windows.** Apple Silicon Macs and Windows on x64 and ARM64. CI builds
and tests all three.

**It works with the Git you have.** gitMedussa uses the Git installed on your machine (version 2.31
or newer) and bundles none. There is no sign-in, no account and no cloud.

**Free forever, and open.** gitMedussa is free and will stay free: no paid tier, no account to
create, and no feature behind a paywall. This is a promise, not a trial period. The source is released
under the GPL-3.0 licence, so you can read it, build it, change it and share it. The copy you
install is yours to keep.

## What it does today

<p align="center">
  <img src="docs/design/screenshots/file-history-blame.png" alt="The file history screen of gitMedussa on the File view with blame on: the list of commits that changed the file, with an Uncommitted changes row at the top, and on the right the file's lines with a blame gutter showing the author, the age and the commit of each block of lines, and two switches, Detect moved lines and Detect copied lines" width="900">
</p>

<p align="center">
  <em>The history of one file, with blame. The list on the left follows the file across renames, with the
  file's uncommitted changes as the top row. On the right, the file with a gutter that says who last
  changed each block of lines, when, and in which commit. The blame fills in as Git answers.</em>
</p>

- **A commit graph across all your branches.** Coloured lanes, branch and tag labels, an avatar on
  every commit, and the message and date beside it. It is designed for histories of 100,000 commits
  and hundreds of branches.
- **Commit details in one click.** Author, date, message, parents and the list of changed files,
  with lines added and removed for each file. Click a parent to jump to it.
- **Diffs you can read.** Unified, split and inline views, word-level highlighting, and an option to
  ignore whitespace. Very large files wait for your say-so instead of freezing the window.
- **File history and blame (since version 0.5.0).** Open it from the History button in a diff, from an icon on a
  changed-file row, or from a right-click menu on a file ("File history", "File blame", "Copy file
  path"). The list follows renames. "Show N later commits" adds the newer ones. The blame has two
  switches, "Detect moved lines" and "Detect copied lines". "Show in graph" jumps to the commit.
- **Your uncommitted work, at a glance.** A row at the top of the graph, marked by a small snake,
  lists what is staged, unstaged and untracked, each with its diff. A file's history has its own
  "Uncommitted changes" row.
- **A left panel to navigate by name.** Local branches, remotes, tags and stashes, with counts, a
  filter box, and how far each branch is ahead of or behind its remote. It folds into a thin
  "Branches" strip (Cmd/Ctrl+B).
- **Panels and columns you can resize (version 0.5.1).** Drag the edge of the left or right panel,
  of the history list, of the blame gutter or of a graph column; a double-click puts it back, and
  the sizes are kept between launches. Cmd/Ctrl+Alt+B folds the right panel.
- **Search commits.** Cmd/Ctrl+F lights up the matching commits and dims the others, with a match
  count. It looks at the first line of the message, the author and the hash.
- **A finder for everything.** Cmd/Ctrl+P opens one box for repositories, branches, tags, stashes,
  the changed files of the selected commit, and commands.
- **Repository tabs.** Open several repositories at once. Cmd/Ctrl+1 to 9 switches between them.
- **It keeps itself up to date.** Edit a file or commit from another program and the view follows,
  with no reload.
- **It remembers.** Your open tabs, recent repositories and view choices come back at the next
  start. They are kept in one small file in your user folder, never in a repository. See
  [the settings file](docs/development/settings-file.md).

<p align="center">
  <img src="docs/design/screenshots/diff-view.png" alt="A file diff in gitMedussa in the unified view, with changed words highlighted inside the removed and added lines, beside the commit graph squeezed to one column" width="900">
</p>

<p align="center">
  <em>A diff in the unified view, with word-level highlighting. The diff is the application's built-in
  sample document, shown in the window of a sample repository.</em>
</p>

Greyed-out buttons in the pictures (Undo, Redo, Pull, Push, Branch, Stash, Pop) belong to features
that are designed but not built yet. The right panel shows the details of a selected commit; in the
pictures nothing is selected, so it is a thin "Details" strip.

## What is not here yet

gitMedussa does not write to a repository. Designed and approved, not built:

- Staging, committing, branches, fetch, pull and push (milestone 2)
- Right-click actions on commits and branches (cherry-pick, revert, reset, tags), and dragging one
  branch onto another to merge or rebase (milestone 3)
- A merge conflict tool and an interactive rebase (milestone 4)

The [roadmap](docs/roadmap.md) says what is built and what is planned.

## Get it

Version 0.4.1 is the latest release. It is on the repository's
[Releases page](../../releases) as a pre-release, with a `.dmg` for macOS on Apple Silicon and a
setup program for Windows on x64 and on ARM64, and a file of checksums. Releases below 1.0.0 are
pre-releases.

- The installers are **unsigned**, so macOS and Windows show a warning when you open them.
  [Installing an unsigned build](docs/development/packaging.md#installing-an-unsigned-build) says
  what to click.
- The minimum system is macOS 27 on Apple Silicon, or Windows on x64 or ARM64.
- The pictures above are of version 0.5.0. Versions 0.5.0 and 0.5.1 are built but **not released
  yet**. 0.5.0 adds the file history and blame, the "Uncommitted changes" row of a file, the
  right-click menu on files and a dark title bar on Windows. 0.5.1 adds resizable panels, dividers
  and graph columns, a collapsible left panel with two keyboard shortcuts, a smaller snake head for
  stashes and "Show blame" from a diff. They are released when the maintainer says so.

## Build it yourself

You need Git 2.31 or newer and the Rust toolchain named in `.github/workflows/ci.yml` (the
`RUST_TOOLCHAIN` variable). From the repository root:

```sh
cargo build --release     # the program lands in target/release/gitmedussa
cargo run --release       # or: cargo run --release -- <folder of a repository>
cargo test --workspace    # headless: no window and no GPU are needed
```

[Packaging and installers](docs/development/packaging.md) says how the installers are made, the
[guide to the code](crates/README.md) says what each crate does, and [local CI](docs/development/local-ci.md)
runs CI's macOS steps on your own Mac.

## Roadmap and status

The product is built in four milestones. Every iteration ends with a working application and a
speed measurement. The full plan is in the [roadmap](docs/roadmap.md).

| Milestone | What you get | State |
|---|---|---|
| 1. Read-only viewer | The commit graph, details, diffs, the left panel, uncommitted changes, automatic refresh, search, a finder, tabs, file history and blame | In progress: iterations 0 to 4 are merged and 0.4.1 is released; iteration 5 (file history and blame) and its fix round 0.5.1 (resizable panels) are built and wait for the merge. A code review and a documentation iteration come before 1.0.0 |
| 2. Writing | Stage, commit, create and switch branches, fetch, pull and push | Planned |
| 3. Right-click and drag-and-drop | Merge, rebase, cherry-pick, reset, stash and tags, from menus and by dragging | Planned |
| 4. Conflicts and rebase | A merge conflict tool and an interactive rebase | Planned |

*Status on 2026-12-13.* Iteration 5 and its fix round 0.5.1 each passed all three speed limits on
their first official run. Nothing of either has been tried on Windows beyond CI, except that the maintainer saw the dark
Windows title bar of 0.5.0 on 2026-12-12 and said it looks good. Nothing of 0.5.1 has been seen on
a screen. The open points for the maintainer are in the
[iteration 5 outcome](docs/roadmap.md#iteration-5-outcome) and the
[fix round 0.5.1 outcome](docs/roadmap.md#fix-round-051-outcome).
Tried by hand on Windows with 0.4.1: search and the tab name. Still untried there: close and quit
leaving no process, right-to-left and emoji text, display sleep and wake.

## How it is made

This repository is also a showcase of agentic coding. A human maintainer sets the direction and
makes every decision. AI subagents (Claude Code) write the code in parallel, each piece tested first
and reviewed by a second agent before it is merged. The maintainer merges and releases. The method
and the history of every decision are written down in the open: see
[how the project is run](CLAUDE.md), the [roadmap](docs/roadmap.md) and the
[architecture decisions](docs/architecture/decisions.md).

## Documentation

| If you want to know | Read |
|---|---|
| What the project is for, and what comes first | [Project priorities](CLAUDE.md#project-priorities): speed, then looks, then one codebase |
| What is built, what is next, and the speed limits | [Roadmap](docs/roadmap.md), its [iteration 5 outcome](docs/roadmap.md#iteration-5-outcome), [fix round 0.5.1 outcome](docs/roadmap.md#fix-round-051-outcome) and [speed gates](docs/roadmap.md#speed-gates-and-the-benchmark) |
| Why it is built the way it is (Rust, GPUI, the `git` program, versions, releases) | [Architecture decisions](docs/architecture/decisions.md) |
| How it looks, and why | [Design decisions](docs/design/decisions.md), the [mockups](docs/design/mockup/README.md) and the [logo](docs/design/logo/) |
| How speed is measured, and every result | [Benchmarks](docs/benchmarks/README.md): method, dataset, gates and results for each iteration |
| How it handles safety: untrusted repositories, credentials, unsigned releases | There is no separate security document yet. What exists: the [threat model for reading a repository](docs/architecture/decisions.md#proposal-for-the-maintainer-threat-model-for-reading-a-repository) (a proposal, not yet confirmed), the [integrations decision](docs/design/decisions.md) (no accounts; your Git's own credentials), [installing an unsigned build](docs/development/packaging.md#installing-an-unsigned-build) and [what changes when signing is added](docs/development/packaging.md#what-changes-when-signing-is-added) |
| How the code is organised, and how to build and test it | [Guide to the code](crates/README.md) and [local CI](docs/development/local-ci.md) |
| How installers and releases are made | [Packaging and installers](docs/development/packaging.md) |
| What the program saves on your disk | [The settings file](docs/development/settings-file.md) |
| How the work is run (worktrees, subagents, tooling) | [CLAUDE.md](CLAUDE.md), [parallel work](docs/development/parallel-work.md) and [agent tooling](docs/development/agent-tooling.md) |
| What was researched before building | [Early GitKraken features and design](docs/research/early-gitkraken-features-and-design.md), [stack options](docs/research/desktop-git-client-stack-options.md), [UI toolkit probe results](docs/research/ui-toolkit-probe-results.md), [file watcher comparison](docs/architecture/watcher-comparison.md) and [the third window drawable](docs/research/gpui-third-drawable.md) |

## Inspiration

gitMedussa is inspired by the early, free versions of GitKraken (2016 to 2017), and the
[research behind that](docs/research/early-gitkraken-features-and-design.md) is in the repository.
Where GitKraken has a kraken, gitMedussa has a Medusa whose snakes rise upward like the branch lanes
of a commit graph. The artwork is in [docs/design/logo](docs/design/logo/).

gitMedussa is an independent project. It is not affiliated with or endorsed by GitKraken or its
makers, and uses none of their code or assets.

## Licence

[GPL-3.0](LICENSE)
