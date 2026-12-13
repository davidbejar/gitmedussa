<p align="center">
  <img src="docs/design/logo/gitmedussa-mark.svg" alt="gitMedussa logo: a Medusa face whose snakes rise like the lanes of a commit graph" width="128">
</p>

<h1 align="center">gitMedussa</h1>

<p align="center">
  <strong>See every branch of a very large Git repository at once.</strong><br>
  A fast, read-only Git history viewer for Apple Silicon Macs and Windows PCs.
</p>

<p align="center">
  <a href="https://github.com/davidbejar/gitmedussa/releases">Download</a> ·
  <a href="https://davidbejar.github.io/gitmedussa/">Documentation</a> ·
  <a href="#how-it-is-built">Built by AI agents, directed by one person</a>
</p>

- **Fast on very large repositories.** Designed and measured on 100,000 commits: the first rows
  appear in about a fifth of a second on a repeat launch, on a MacBook Pro with an M1 Pro chip.
- **Light.** About a 3 MB download on a Mac, and about 80 MB of memory at rest with 100,000
  commits open: about 107 MB while scrolling, more after a very large diff
  ([figures](#speed-and-memory)).
- **Changes nothing in your repositories.** [A test](crates/gitmedussa-core/src/git/run/hostile.rs)
  runs every kind of Git command gitMedussa uses and checks that the repository stays the same,
  byte for byte. Its own code makes no network connections.
- **Works beside your terminal.** It uses the Git already on your computer. Commit, switch
  branches or fetch in your terminal or editor, and the window updates by itself.
- **Free forever, open source, no account.** Under GPL-3.0-only, anyone may use, change and share
  the code, and shared changes keep the same licence.

**Read-only, for now.** This version cannot commit, stage, check out, fetch, pull or push. Writing
is the next milestone, after the first one is finished ([what is next](#what-is-next)).

<!-- picture: overview | The main window at 1440 x 900 points, built from the 0.5.1 source, on the invented demo repository: three repository tabs; the branches panel open with Local folders and a tick on the checked-out branch; the graph with crossing coloured lanes, branch and tag labels and initials avatars; the Uncommitted changes row with its snake head at the top; nothing selected, so the details panel is the thin Details strip; the start of the status-bar path redacted | alt: The gitMedussa window: three repository tabs at the top, the branches panel on the left, and in the middle a commit graph with coloured lanes, branch and tag labels and the initials of each author, under an Uncommitted changes row marked by a small snake head | caption: An invented demo repository, with two more open as tabs. -->

## What you can do with it

Keys are written for the Mac. On Windows, use Ctrl for Cmd and Alt for Option.

### See every branch at once

<!-- picture: graph-lanes | A close-up, CROPPED from the full window to the graph alone (no side strips, no toolbar, no status bar), at the top of the demo repository's history, both side panels folded so the graph has the width before the crop: several coloured lanes branching and merging, branch and tag labels, initials avatars, and the Uncommitted changes row with its snake head | alt: A close-up of the gitMedussa commit graph: coloured lanes that branch and merge, branch and tag labels beside their commits, and the initials of each author | caption: One coloured lane per branch, with branch and tag labels on the commits they point to. -->

Open a repository and its whole history appears as one graph, newest first, with every local and
remote branch and every tag. Each branch runs down its own coloured lane; each commit shows its
author's initials, message and date. Uncommitted changes are the top row, each stash sits beside
the commit it was made on, and the branches panel jumps to any branch, tag or stash in one click.

### See what a commit changed

<!-- picture: open-commit-diff | Animation, as a GIF in the README, of the invented demo repository: a few commits are selected in turn and the details panel shows each one's message and changed files with lines added and removed; then a file is clicked and its diff opens beside the one-column graph, in the split layout with the changed words marked if the animation's settings allow; then the diff closes | alt: Commits being selected in gitMedussa, their changed files appearing in the details panel, and one file's diff opening beside a narrow column of the graph | caption: One click on a commit shows what it changed; one click on a file shows its diff. -->

Click a commit to see its author, date, message and changed files, with the lines added and
removed. Click a file for its diff, in one of three layouts with the changed words highlighted,
beside a one-column graph that keeps your place. Uncommitted changes open the same way.

### See who changed a line

<!-- picture: history-blame | The file history screen for the demo repository's long file, on the File view with blame complete: on the left the list of commits that changed the file, with a Renamed from row in view if possible; on the right the file's lines with the blame gutter showing author, age and commit beside each block of lines; the Detect moved lines and Detect copied lines switches visible | alt: The file history screen of gitMedussa: a list of the commits that changed one file on the left, and on the right the file's text with a gutter naming the author, the age and the commit of each block of lines | caption: The history of one file, with blame: who last changed each block of lines, when, and in which commit. -->

Right-click a changed file and choose "File history" to list the commits that changed it,
following renames. "Show blame" adds a gutter that names who last changed each block of lines,
when, and in which commit. "Show in graph" takes the commit selected in the list back to its place
in the full history.

### Find a commit in a long history

<!-- picture: search | The graph of the demo repository with a word typed in the Search commits box (Cmd+F): the matching commits highlighted, the rest dimmed, the count of matches in the box | alt: The gitMedussa commit graph with a search word typed: the matching commits stand out and the others are dimmed | caption: Matching commits light up where they are in the history; the rest dim. -->

Press Cmd+F and type: matching commits light up where they sit in the history, and the rest dim.
Search looks at the first line of each message, the author's name and email, and the start of
each commit hash.

### Jump to anything by name

<!-- picture: finder | The finder (Cmd+P) open over the window with a short query that hits a branch, a changed file and a command, so that those groups show; no row of the repositories group (those rows show folder paths) | alt: gitMedussa's finder: one search box over the window, with matching branches, files and commands listed in groups below it | caption: The finder: one box for repositories, branches, tags, stashes, changed files and commands. -->

Press Cmd+P to open the finder, gitMedussa's own search box (not the macOS Finder). A few letters
reach any open or recent repository, branch, tag, stash, file of the selected commit, or command.

### Keep several repositories open

Each repository opens in its own tab, and background tabs stay loaded; Cmd+1 to Cmd+9 switch
between them, and Cmd+B and Cmd+Option+B hide the side panels. Your tabs, view choices and panel
sizes come back at the next start.

Every feature, shortcut and limit is in the
[user guide](https://davidbejar.github.io/gitmedussa/guide/tour/).

## What is next

gitMedussa is built in four milestones. The first is this read-only viewer: its features are
built, and it becomes version 1.0.0 once its code review and documentation are finished. The
current version is 0.5.1.

- **Milestone 2:** stage, commit, create and switch branches, fetch, pull and push.
- **Milestones 3 and 4:** merge, rebase, cherry-pick, reset, stash and tags from right-click menus
  and by drag-and-drop; then a merge conflict tool and interactive rebase.

No dates are set. The [roadmap](https://davidbejar.github.io/gitmedussa/project/roadmap/) has the
detail.

## Get it

The installers are on the [Releases page](https://github.com/davidbejar/gitmedussa/releases);
versions before 1.0.0 are published as pre-releases.

- **Mac:** the `.dmg`, for Apple Silicon and macOS 27 or later.
- **Windows:** the setup program for x64 or for ARM64. It installs for your user only, without
  administrator rights.

You also need Git 2.31.0 or newer; gitMedussa bundles none. There is no Linux or Intel Mac
version.

The installers are not signed, so the first launch takes one more step. On a Mac, allow the app
once in System Settings, under "Privacy & Security", with "Open Anyway". On Windows, SmartScreen
may stop the installer, and a computer managed by a company may block it. These steps come from
Apple's and Microsoft's own pages and have not been tried on the published files; the
[install page](https://davidbejar.github.io/gitmedussa/guide/install/) has them in full.

On Windows, continuous integration (CI) builds and tests gitMedussa for x64 and ARM64, but it has
had less use by hand there than on the Mac, and its speed has been measured only on a Mac.

## Speed and memory

Speed and low memory come first in this project, ahead of every feature. Each release is measured
once on a generated repository of 100,000 commits and about 400 branches. For 0.5.1, on a MacBook
Pro with an M1 Pro chip: the first rows in a median of 217 ms over ten launches after two warm-up
launches, and 78.4 MB of memory at rest, about 107 MB while scrolling. That is one run on one Mac.
[Performance](https://davidbejar.github.io/gitmedussa/performance/overview/) has the method, the
limits, every result and the cases that use more memory.

## How it is built

gitMedussa is also an open example of building software with AI agents: one person, the
maintainer, decides, and a team of AI coding agents (Claude Code) writes the code, tests and
documents. The decisions, what the reviews found, every benchmark result and the places where
the rules were not kept are in this repository.

```mermaid
flowchart TB
  subgraph s1 [" "]
    direction LR
    A["Interview"] --> B["Plan explained"] --> C["Maintainer says go"]
  end
  subgraph s2 [" "]
    direction LR
    D["Subagents build on branches"] --> E["Independent review"] --> F["Merge into the iteration branch"]
  end
  subgraph s3 [" "]
    direction LR
    G["Benchmark"] --> H["One pull request"] --> I["Maintainer merges and releases"]
  end
  s1 --> s2 --> s3
```

The rules, in [`CLAUDE.md`](CLAUDE.md): only the maintainer answers design questions and gives the
go; every change in behaviour starts with a failing test, except what a test cannot see, such as
painting; a second agent reviews each piece before it is merged; only the maintainer merges into
`main` and releases. Each pass through this loop, an iteration, adds one whole feature.

Up to version 0.5.1: two weeks, 28 pull requests, 1,966 commits and 4,394 Rust test functions.
Most commits name their model in a `Co-Authored-By` line, but the agent writes that line itself
and the maintainer is the Git author of every commit, so the line is the agent's statement, not
proof. The maintainer's hours and the cost in money are not recorded; some pull requests list
their subagents' tokens, about 5.0 million for iteration 1 and 5.3 million for iteration 2,
without the main agent's own.

Two moments from the record:

- **A library turned down by measurement.** Before the first feature, a ready-made library of
  interface components was tried: it added about 177 ms to the start-up of an empty window and 11
  to 17 MB of memory, so the project built its whole interface itself, on GPUI, the Zed editor's
  interface library.
- **A cost caught by a test.** A test counts the memory allocations of one full redraw of the
  window. The collapsible side panels of 0.5.1 raised that count by 72, and the same version cut
  it below 0.5.0's (2,459 against 2,641 in the wider layout). The record also says that the
  test's limits were set after the code, not as a failing test first.

The [Method](https://davidbejar.github.io/gitmedussa/method/overview/) pages explain the rules,
roles and models, and reviews; the
[iteration reports](https://davidbejar.github.io/gitmedussa/project/iterations/) record what was
built and where the rules were not kept.

## Build it yourself

You need Git 2.31.0 or newer and Rust. CI uses Rust 1.100.1; on a Mac, the only setup known to
work is macOS 27 with Xcode 27.

```sh
git clone https://github.com/davidbejar/gitmedussa.git
cd gitmedussa
cargo run --release -p gitmedussa
```

[Building gitMedussa](https://davidbejar.github.io/gitmedussa/development/build/) covers the
tests, the Windows targets and running CI's checks on your own Mac.

## Documentation

The [documentation site](https://davidbejar.github.io/gitmedussa/) has a
[user guide](https://davidbejar.github.io/gitmedussa/guide/tour/) and pages on the
[architecture](https://davidbejar.github.io/gitmedussa/architecture/overview/),
[performance](https://davidbejar.github.io/gitmedussa/performance/overview/),
[method](https://davidbejar.github.io/gitmedussa/method/overview/),
[security](https://davidbejar.github.io/gitmedussa/security/data-handling/) and
[development](https://davidbejar.github.io/gitmedussa/development/build/).

## Inspiration

gitMedussa is inspired by the early, free versions of GitKraken (2016 to 2017), and the
[research behind that](docs/research/early-gitkraken-features-and-design.md) is in the repository.
Where GitKraken has a kraken, gitMedussa has a Medusa whose snakes rise like the lanes of a commit
graph ([the artwork](docs/design/logo/)). gitMedussa is an independent project. It is not
affiliated with or endorsed by GitKraken or its makers, and uses none of their code or assets.

## Licence

gitMedussa is free software under GPL-3.0-only, the GNU General Public License, version 3 only
([LICENSE](LICENSE)).
