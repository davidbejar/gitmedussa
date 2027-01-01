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
  appear in about a fifth of a second on a repeat launch, on a MacBook Pro with an M1 Pro chip
  ([how it was measured](#speed-and-memory)).
- **Light.** About a 3 MB download on a Mac. With 100,000 commits open it uses about 94 MB of
  memory at rest and about 103 MB after five minutes of scrolling, and more after a very large
  diff.
- **Changes nothing in your repositories.** [A test](crates/gitmedussa-core/src/git/run/hostile.rs)
  runs every kind of Git command gitMedussa uses and checks that the repository stays the same,
  byte for byte. Its own code makes no network connections.
- **Works beside your terminal.** It uses the Git already on your computer. Commit, switch
  branches or fetch in your terminal or editor, and gitMedussa picks the changes up by itself.
- **Free forever, open source, no account.** Under GPL-3.0-only, anyone may use, change and share
  the code, and shared changes keep the same licence.

**Read-only, for now.** This version cannot commit, stage, check out, fetch, pull or push. Writing
is the next milestone, after the first one is finished ([what is next](#what-is-next)).

<p align="center"><img src="docs/assets/screens/overview.png" alt="The gitMedussa window: three repository tabs at the top, the branches panel on the left, and in the middle a commit graph with coloured lanes, branch and tag labels and the initials of each author, under an Uncommitted changes row marked by a small snake head" width="900"></p>

<p align="center"><sub>An invented demo repository, with two more open as tabs.</sub></p>

## What you can do with it

Keys are written for the Mac. On Windows, use Ctrl for Cmd and Alt for Option.

### See every branch at once

<p align="center"><img src="docs/assets/screens/graph-lanes-crop.png" alt="A close-up of the gitMedussa commit graph: coloured lanes that branch and merge, branch and tag labels beside their commits, and the initials of each author" width="760"></p>

<p align="center"><sub>One coloured lane per branch, with branch and tag labels on the commits they point to.</sub></p>

Open a repository and its whole history appears as one graph, newest first, with every local and
remote branch and every tag. Each branch runs down its own coloured lane; each commit shows its
author's initials, message and date. Uncommitted changes are the top row, each stash sits beside
the commit it was made on, and the branches panel jumps to any branch, tag or stash in one click.

### See what a commit changed

<p align="center"><img src="docs/assets/screens/open-commit-diff.gif" alt="Commits being selected in gitMedussa, their changed files appearing in the details panel, and one file's diff opening beside a narrow column of the graph" width="760"></p>

<p align="center"><sub>One click on a commit shows what it changed; one click on a file shows its diff.</sub></p>

Click a commit to see its author, date, message and changed files, with the lines added and
removed. Click a file for its diff, in one of three layouts with the changed words highlighted,
beside a one-column graph that keeps your place. Uncommitted changes open the same way.

### Compare two commits

<p align="center"><img src="docs/assets/screens/compare.png" alt="Two commits selected in gitMedussa, both rows tinted, and the details panel on the right reading Comparing 2 commits with the two ends of the comparison and the 24 changed files" width="900"></p>

<p align="center"><sub>Two commits picked, and one list of everything that changed between them.</sub></p>

Cmd-click a second commit, or Shift-click to select a range, and the details panel shows what
changed from the oldest selected commit to the newest, as one list of files with their diffs.

### Show only the branches you need

<p align="center"><img src="docs/assets/screens/hide-and-solo.png" alt="gitMedussa with two branches hidden: their rows in the branches panel are dimmed with a closed eye, a line under the filter box reads 2 branches hidden with a Show all link, and the graph has lost their commits" width="900"></p>

<p align="center"><sub>Two branches hidden: dimmed rows, a Show all link, and a smaller graph.</sub></p>

Hide a branch with the eye beside its name, or right-click it and choose Solo to hide all the
others. The graph keeps only the commits that the branches still shown, the tags, the stashes and
the checked-out commit lead to. "Show all" brings everything back.

### See who changed a line

<p align="center"><img src="docs/assets/screens/history-blame.png" alt="The file history screen of gitMedussa: a list of the commits that changed one file on the left, and on the right the file's text with a gutter naming the author, the age and the commit of each block of lines" width="760"></p>

<p align="center"><sub>The history of one file, with blame: who last changed each block of lines, when, and in which commit.</sub></p>

Right-click a changed file and choose "File history" to list the commits that changed it,
following renames. "Show blame" adds a gutter that names who last changed each block of lines,
when, and in which commit. "Show in graph" takes the commit selected in the list back to its place
in the full history.

### Find a commit in a long history

<p align="center"><img src="docs/assets/screens/search.png" alt="The gitMedussa commit graph with the word wind typed in the search box: the matching commits stand out, the others are dimmed, the counter reads 2 of 145, and the details panel shows the current match" width="760"></p>

<p align="center"><sub>Matching commits light up where they are in the history; the rest dim.</sub></p>

Press Cmd+F and type: matching commits light up where they sit in the history, and the rest dim.
Search looks at the first line of each message, the author's name and email, and the start of
each commit hash.

### Jump to anything by name

<p align="center"><img src="docs/assets/screens/finder.png" alt="gitMedussa's finder: one search box over the window, with a short query and the matching branches and stashes listed below it" width="760"></p>

<p align="center"><sub>The finder: one box for repositories, branches, tags, stashes, changed files and commands.</sub></p>

Press Cmd+P to open the finder, gitMedussa's own search box (not the macOS Finder). A few letters
reach any open or recent repository, branch, tag, stash, file of the selected commit, or command.

### Keep several repositories open

<p align="center"><img src="docs/assets/screens/tab-bar.png" alt="gitMedussa's tab bar with three repository tabs, the first one active, and a + after the last tab" width="760"></p>

<p align="center"><sub>The tab bar: one tab for each open repository.</sub></p>

Each repository opens in its own tab, and background tabs stay loaded; Cmd+1 to Cmd+9 switch
between them, and Cmd+B and Cmd+Option+B hide the side panels. Your tabs, view choices and panel
sizes come back at the next launch.

Every feature, shortcut and limit is in the
[user guide](https://davidbejar.github.io/gitmedussa/guide/tour/).

## What is next

gitMedussa is built in four milestones. The first is this read-only viewer. A few more read-only
features come first, from version 0.6.0; it becomes version 1.0.0 once its code review and
documentation are finished. The current version is 0.6.2.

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
once on a generated repository of 100,000 commits and about 400 branches. For 0.6.2, on a MacBook
Pro with an M1 Pro chip: the first rows in a median of 197 ms over ten launches after two warm-up
launches, and at most 94.0 MB of memory at rest, about 103 MB after five minutes of scrolling. The
memory at rest is 17 % higher than in 0.6.1 (80.1 MB), because the window now usually keeps a third
drawing buffer. That is one run on one Mac.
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

The rules are in [`CLAUDE.md`](CLAUDE.md). Only the maintainer answers design questions, and
every change in behaviour starts with a failing test, except what a test cannot see, such as
painting. Each pass through the loop, an iteration, adds one whole feature.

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
built and, when it happened, where the rules were not kept.

## Build it yourself

You need Git 2.31.0 or newer and Rust. CI uses Rust 1.100.1; on a Mac, the only setup verified to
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
