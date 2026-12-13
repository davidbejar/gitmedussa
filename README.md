<p align="center">
  <img src="docs/design/logo/gitmedussa-mark.svg" alt="The gitMedussa logo: a green Medusa face with five coloured snakes rising from it like the lanes of a commit graph" width="128">
</p>

<h1 align="center">gitMedussa</h1>

<p align="center">
  <strong>See your whole Git history, every branch at once.</strong><br>
  A free, open-source desktop Git client for macOS and Windows, built to stay fast on very large repositories.
</p>

<p align="center">
  <a href="https://github.com/davidbejar/gitmedussa/releases">Download</a> ·
  <a href="https://davidbejar.github.io/gitmedussa/">Documentation</a> ·
  <a href="#how-it-is-built-one-maintainer-a-team-of-ai-agents">How it is built</a>
</p>

<!-- picture: overview | The main window at 1440 x 900 points, built from 0.5.1, on the invented demo repository: three repository tabs; the branches panel open with Local folders and a tick on the checked-out branch; the graph in the wide layout with crossing coloured lanes, branch and tag labels and initials avatars; the Uncommitted changes row with its snake head at the top; nothing selected, so the details panel is the thin Details strip; the start of the status-bar path redacted | alt: The gitMedussa window: three repository tabs at the top, the branches panel on the left, and in the middle a commit graph with coloured lanes, branch and tag labels and the initials of each author, under an Uncommitted changes row marked by a small snake head | caption: An invented demo repository, with two more open as tabs. The dimmed buttons in the toolbar, such as Pull, Push, Branch and Stash, belong to features that are not built yet. -->

gitMedussa draws a Git repository the way you picture it: as a map. Each branch runs down its own
coloured lane, each commit shows who made it and when, and one click shows what changed. It is for
developers and reviewers who want to understand a project's history at a glance.

- **Fast on large repositories.** Designed for 100,000 commits and hundreds of branches, and
  measured on a test repository of that size.
- **Light.** Low memory use, and a download of about 3 MB on a Mac.
- **Mac and Windows.** Macs with Apple Silicon, and Windows on x64 and ARM64, from one codebase.
- **Free forever, and open source.** No paid tier and no account. The code is under GPL-3.0.

## Today: a fast way to read history

gitMedussa reads your repository and never changes it. It has no command that commits, switches
branches, stashes, pulls or pushes, and [a test](crates/gitmedussa-core/src/git/run/hostile.rs)
runs every Git command it uses against a repository and checks that not one byte of it changes.
Its own code makes no network connections either, and it keeps Git off the network. Writing comes
next, in the second milestone of the [roadmap](#roadmap).

So today it is for reading history: how the branches grew and merged, what each commit changed,
and who last changed a line, and when. Keep committing from your terminal or editor as usual;
gitMedussa notices the changes on disk and updates itself.

## Get it

Download the installer for your computer from the
[Releases page](https://github.com/davidbejar/gitmedussa/releases):

- **Mac:** the `.dmg`, for Macs with Apple Silicon and macOS 27 or later. Drag gitMedussa to
  Applications.
- **Windows:** the setup program for x64 or for ARM64. It installs for your user only, without
  administrator rights.

You also need **Git 2.31.0 or newer**: gitMedussa uses your Git and bundles none. The installers
are unsigned, so the first launch takes one extra step
([see below](#first-launch-of-an-unsigned-build)). Releases are pre-releases until version 1.0.0.

On Windows, gitMedussa is built and tested by CI but has been tried by hand less than on the Mac,
and its speed has been measured only on the Mac.

## What you can do with it

Shortcuts are written for the Mac. On Windows, use Ctrl where it says Cmd.

### See the whole history as one graph

<!-- picture: scroll | Animation, 4 to 8 seconds, of the invented demo repository: the graph scrolled quickly down through the history and back, with lanes, labels and avatars moving smoothly; a merge commit selected | alt: The commit graph of a demo repository scrolling quickly, its coloured lanes branching and merging | caption: Scrolling the graph of an invented demo repository. -->

Open a repository and its whole history appears as one graph: every local branch, remote branch
and tag, newest first. Each branch keeps its own coloured lane, each commit shows its author's
initials, its message and its date, and branch and tag names mark the commits they point to.
Uncommitted changes are the top row, marked by a snake head from the logo, and each stash is a row
attached to the commit it was made on. In the branches panel on the left, one click on a branch,
tag or stash jumps to it in the graph, and branches that track a remote show how far ahead or
behind they are.

### Inspect a commit and read its diff

<!-- picture: open-commit-diff | Animation, 4 to 8 seconds, of the invented demo repository: a commit is clicked, the details panel shows its message and its changed files with lines added and removed, a file is clicked and its diff opens beside the one-column graph, then the diff closes | alt: A commit being selected in gitMedussa, its changed files appearing in the details panel, and one file's diff opening beside a narrow column of the graph | caption: One click on a commit shows what it changed; one click on a file shows its diff. -->

Click a commit to see its author, date, full message and parents, and the files it changed with
the lines added and removed. Click a file to read its diff, unified, split or inline, with the
changed words highlighted. The graph narrows to one column beside the diff, so you keep your place.
Uncommitted changes open the same way, as Staged, Unstaged and Untracked lists.

### Follow a file through time and see who last changed each line

<!-- picture: history-blame | The file history screen for the demo repository's long file, on the File view with blame complete: on the left the list of commits that changed the file, with a Renamed from row in view if possible; on the right the file's lines with the blame gutter showing author, age and commit beside each block of lines; the Detect moved lines and Detect copied lines switches visible | alt: The file history screen of gitMedussa: a list of the commits that changed one file on the left, and on the right the file's text with a gutter naming the author, the age and the commit of each block of lines | caption: The history of one file, with blame: who last changed each block of lines, when, and in which commit. -->

Right-click a changed file and choose File history: every commit that changed the file, going back
in time and following renames, each with its diff. On the File view, Show blame adds a gutter that
says who last changed each block of lines, when, and in which commit, filled in as Git answers.
Show in graph takes you to that commit in the full history.

### Find commits, branches and commands

<!-- picture: finder | The finder (Cmd+P) open over the window with a short query that hits a branch, a changed file and a command, so that several groups show (BRANCHES, FILES, COMMANDS, REPOSITORIES); any home-folder part of a repository path in it redacted like the status bar | alt: The gitMedussa finder: one search box over the window, with matching branches, files, commands and repositories listed in groups below it | caption: The finder: one box for repositories, branches, tags, stashes, changed files and commands. -->

Search commits (Cmd+F) lights up the matching commits and dims the rest, so each match stays in the
shape of the history. It looks at the first line of each message, the author's name and email, and
the start of each commit hash. The finder (Cmd+P) is one box, with fuzzy matching, for
repositories, branches, tags, stashes, the selected commit's files, and commands.

### Keep several repositories open

Each repository opens in its own tab, as in the picture at the top, and Cmd+1 to Cmd+9 jump
straight to one. A tab in the background stays loaded, so switching back does not reload it. Your
tabs, view choices and panel sizes come back the next time you start gitMedussa.

### Arrange the window

<!-- picture: panels-collapsed | Both side panels folded into their thin Branches and Details strips, the graph using the full width; if possible, a divider under the pointer showing its accent line | alt: The gitMedussa window with both side panels folded into thin vertical strips labelled Branches and Details, and the commit graph across the full width | caption: Both side panels folded away with Cmd+B and Cmd+Alt+B, leaving the graph the whole width. -->

Drag a divider to resize the branches panel, the details panel, a graph column, the file history
list or the blame gutter; double-click it to reset it. Cmd+B folds the branches panel into a thin
strip, and Cmd+Alt+B does the same for the details panel. The sizes are kept between launches.

### Work from the keyboard

<!-- picture: command-palette | The finder in commands mode (Cmd+Shift+P) with an empty query: the commands that run, and below them the greyed-out commands for features not built yet (Stage all changes, Pull, Push and others) | alt: The gitMedussa finder listing commands only, with the commands for features not built yet shown greyed out | caption: Every command in one list. Commands for features not built yet are greyed out. -->

Cmd+O opens a repository, Cmd+P the finder, Cmd+F commit search and Cmd+R refreshes; the arrow
keys move through the history and Escape closes a diff. Cmd+Shift+P opens the finder with commands
only, where the commands for features not built yet, such as Stage all changes, Pull and Push, are
greyed out.

Every feature, shortcut and limit is in the
[user guide](https://davidbejar.github.io/gitmedussa/guide/tour/).

## Fast and light, measured

Speed and low memory come first in this project, ahead of every feature. Every iteration is
measured on the maintainer's MacBook Pro (M1 Pro) with a generated test repository of 100,000
commits and about 400 branches. In the official run for version 0.5.1:

- **About a fifth of a second** from launch to the first rows on screen: a median of 217 ms over
  ten launches, after one warm-up launch.
- **About 80 to 110 MB of memory** with that history open: 78.4 MB just after it opened, and about
  107 MB while scrolling through it for five minutes, growing by less than 1 % in that time.
- **Smooth scrolling:** the median frame took 8.3 ms, one refresh of the 120 Hz display, and 99 %
  of frames took 10.8 ms or less.

At rest, with the file watcher on, it used no measurable processor time. These figures come from
one run on one Mac; Windows has not been measured.

How it gets there: gitMedussa is written in Rust, with no garbage collector and no web view, and
its window is drawn on the graphics card by GPUI, the interface library of the Zed editor. It
streams the history from your own Git and draws the first 64 commits while the rest are still
arriving. Its lists and diffs draw only the rows in view, and it keeps commits in compact batches,
not one object each.

The limits every version must pass, the method and every result are in the
[Performance](https://davidbejar.github.io/gitmedussa/performance/overview/) part of the
documentation.

## How it is built: one maintainer, a team of AI agents

gitMedussa is also a public example of a way to build software. One maintainer directs a team of
AI coding agents (Claude Code) under written rules, and the whole record is in this repository: the
rules, every decision, what the reviews found, every benchmark result, and the places where the
rules were not kept.

The rules, in short (the full text is in [`CLAUDE.md`](CLAUDE.md)):

- **The maintainer decides** every feature and design question, and approved the main screens as
  mockups before they were built. Agents may prepare a question but never answer it.
- **Agents make every change.** A main agent plans, briefs and reviews; subagents write the code,
  tests and documents in parallel, each in its own git worktree, on a model chosen for the task.
- **Test first.** Every change in behaviour starts with a failing test. The one exception approved
  for the product is code the test platform cannot observe, such as painting.
- **Reviewed by another agent.** A second agent that did not write a change reviews it before it
  is merged.
- **Measured.** Every iteration ends with the benchmark on the maintainer's Mac, against three
  limits the maintainer set.
- **A person merges.** Only the maintainer merges into `main`, and only the maintainer's word
  releases a version.

What that produced, up to version 0.5.1:

- **Two weeks** from the first commit, on 2026-11-30, to the merge of 0.5.1 on 2026-12-13.
- **28 pull requests**, each merged by the maintainer.
- **1,966 commits** on `main`: 1,229 name Claude Sonnet 5.5 in their `Co-Authored-By` line, 579
  Claude Opus 5.5, 74 Claude Haiku 5.5 and 7 Claude Fable 5.2 (the first day's research and
  design); the other 77 are 76 merges and one ordinary commit, and name no model. Every commit has
  the maintainer as its Git author, and the agent writes the model line itself, so it is a
  statement of record, not proof.
- **4,394 Rust test functions**, counted in the code, not in a test run. CI runs the tests on
  macOS, Windows x64 and Windows ARM64.

Three moments from the record:

- **A cost caught by measurement.** In 0.5.1, a test that counts the memory allocations of one full
  redraw of the window, with 500 commits, showed that the new side panels had added 72 to the
  count. The same round built the icon shapes once and kept them, and the count fell below
  0.5.0's: 2,459 against 2,641 in the wide layout. The record also says plainly that the limits in
  that test were set after the code, not as a failing test first.
- **A Windows defect caught by CI.** In the same round, CI on Windows found what the Mac runs had
  missed: the key that opens and closes the details panel did nothing on the welcome screen. It was
  fixed the usual way: a failing test, then the fix.
- **A library turned down by measurement.** In iteration 0, a ready-made library of interface
  components added about 177 ms to the start-up of an empty window and 11 to 17 MB of memory, so it
  was not adopted. Every part of the interface, from the text boxes to the diff view, is the
  project's own, built on GPUI.

The [Method](https://davidbejar.github.io/gitmedussa/method/overview/) part of the documentation
tells the whole story: the rules and why they exist, the roles and models, how reviews work, and
the report of every iteration, including where the method was not kept.

## First launch of an unsigned build

The installers are not signed, so both systems warn you the first time:

- **Mac:** macOS refuses to open the app at first. Allow it once in System Settings, under Privacy
  & Security, with Open Anyway.
- **Windows:** SmartScreen may stop the installer, and some computers block unsigned installers
  altogether.

The [install page](https://davidbejar.github.io/gitmedussa/guide/install/) of the user guide says
what to click. Each release also has a `SHA256SUMS` file to check your download against.

## Build it yourself

You need Git 2.31.0 or newer and Rust (CI pins the version in
[`.github/workflows/ci.yml`](.github/workflows/ci.yml)). Then:

```sh
git clone https://github.com/davidbejar/gitmedussa.git
cd gitmedussa
cargo run --release
```

[Building gitMedussa](https://davidbejar.github.io/gitmedussa/development/build/) covers the rest:
the tests, which run headless, the Windows targets, and running CI's checks on your own Mac.

## Documentation

The documentation site, <https://davidbejar.github.io/gitmedussa/>, has five parts:

- [User guide](https://davidbejar.github.io/gitmedussa/guide/install/): installing, a tour of the
  window, and every feature, shortcut and limit.
- [Architecture](https://davidbejar.github.io/gitmedussa/architecture/overview/): how the
  application is put together, with diagrams and one record per design decision.
- [Performance](https://davidbejar.github.io/gitmedussa/performance/overview/): the limits every
  version must pass, the method, the test repository and every result.
- [Security](https://davidbejar.github.io/gitmedussa/security/data-handling/): what the application
  reads, writes and sends, its threat model, and how releases are built.
- [Development and method](https://davidbejar.github.io/gitmedussa/development/build/): building,
  testing and releasing, and how the project is run with AI agents.

## Roadmap

- **Milestone 1, a read-only viewer:** built. It becomes version 1.0.0 once its code review and
  documentation are done.
- **Milestone 2, writing:** stage, commit, create and switch branches, fetch, pull and push.
- **Milestones 3 and 4:** merge, rebase, cherry-pick, reset, stash and tags from right-click menus
  and by drag-and-drop; then a merge conflict tool and interactive rebase.

No dates are set. The [roadmap](https://davidbejar.github.io/gitmedussa/project/roadmap/) has the
detail.

## Inspiration

gitMedussa is inspired by the early, free versions of GitKraken (2016 to 2017), and the
[research behind that](docs/research/early-gitkraken-features-and-design.md) is in the repository.
Where GitKraken has a kraken, gitMedussa has a Medusa whose snakes rise upward like the branch lanes
of a commit graph. The artwork is in [docs/design/logo](docs/design/logo/).

gitMedussa is an independent project. It is not affiliated with or endorsed by GitKraken or its
makers, and uses none of their code or assets.

## Licence

gitMedussa is free software under the GNU General Public License, version 3 only
([GPL-3.0-only](LICENSE)).
