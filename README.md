<p align="center">
  <img src="docs/design/logo/gitmedussa-mark.svg" alt="gitMedussa logo: a green Medusa face with five coloured snakes rising like branch lanes" width="160">
</p>

<h1 align="center">gitMedussa</h1>

<p align="center">
  <strong>See your whole Git history, instantly.</strong><br>
  A fast, light and beautiful Git client for macOS and Windows, built around a visual commit graph.
</p>

<p align="center">
  <img src="docs/design/screenshots/main-window.png" alt="The gitMedussa main window on a sample repository with three repository tabs (harbor, lantern and atlas) above the toolbar and its Search commits box: a coloured commit graph with branch labels and avatars in the middle, the branch list on the left, and the right panel collapsed to a thin Details strip" width="900">
</p>

<p align="center">
  <em>The current build (iteration 4) with three synthetic sample repositories open as tabs. The
  window shows the third one's history of 3,000 commits; the start of the path in the status bar
  is covered.</em>
</p>

Note on the pictures: the greyed-out toolbar buttons (Undo, Redo, Pull, Push, Branch, Stash and
Pop), the search box and the staging and commit panel belong to features that are designed but
not built yet. Today gitMedussa only reads. The right panel shows the details of a selected commit;
in the pictures nothing is selected, so it is collapsed to a thin "Details" strip.

## What is gitMedussa?

Every project has a story: who changed what, on which branch, and when. Git keeps that story, but
it hides it behind a command line. A good Git client lets you simply look at it.

gitMedussa is a desktop Git client that draws your repository as a living map. Branches run side
by side as coloured lanes, every commit has a face and a name, and one click shows you exactly
what changed. It is made for developers, reviewers and team leads who want to understand a
project's history at a glance, without waiting for a heavy application to catch up.

It is free forever, with no paid tier, it is open source, and it needs no account. It works with
the Git you already have and with the remotes and credentials you already use.

## What it does

**Today** (the first five iterations of the first milestone are built):

- **A commit graph across all your branches.** Coloured lanes, branch and tag labels, an avatar
  on every commit, and the message and date beside it. It is designed for histories of 100,000
  commits and hundreds of branches.
- **Commit details in one click.** Author, date, message, parents and the list of changed files,
  with lines added and removed for each file. Click a parent to jump to it.
- **Diffs you can read.** Unified, split and inline views, word-level highlighting so you see
  the exact words that changed, and an option to ignore whitespace. Very large files wait for your
  say-so instead of freezing the window.
- **A left panel to navigate by name.** Local branches, remotes, tags and stashes, with real
  counts, folders for branch names such as `feature/login`, a filter box, and how far each branch
  is ahead of or behind its remote. One click jumps the graph to the item.
- **Your uncommitted work, at a glance.** A work-in-progress row hangs from the commit you are on
  and lists what is staged, unstaged and untracked, each with its diff.
- **It keeps itself up to date.** Edit a file or commit from another program and the view follows,
  with no reload.
- **Search commits.** Type in the search box (Cmd/Ctrl+F) and the matching commits light up while
  the others dim, with a match count. Enter and Shift+Enter step through the matches. It looks at
  the first line of the message, the author and the hash, and the graph stays whole. Two arrows
  at the right end of the box step to the previous and the next match.
- **A finder for everything.** Cmd/Ctrl+P opens one box for open and recent repositories,
  branches, tags, stashes, the changed files of the selected commit (Enter opens the diff) and
  commands. Cmd/Ctrl+Shift+P shows the commands only. Commands that write are listed greyed out.
- **Repository tabs.** Open several repositories at once and switch with Cmd/Ctrl+1 to 9 or
  Ctrl+Tab. Cmd/Ctrl+W closes a tab. Opening a folder that is already open switches to its tab.
- **About.** A card with the logo, the version and the commit the program was built from, and a
  link to the repository. It opens from the application menu on the Mac and from the finder's
  command "About gitMedussa".
- **It remembers.** The open tabs, the recent repositories and your view choices (diff layout,
  word diff, whitespace, path or tree list, column and panel widths) come back at the next start.
  They are kept in one small file in your user folder, never in a repository.
- **Safe by design.** This stage only reads. gitMedussa never changes your repository.

<p align="center">
  <img src="docs/design/screenshots/diff-view.png" alt="A file diff in gitMedussa in the unified view, with changed words highlighted inside the removed and added lines, beside the commit graph squeezed to one column" width="900">
</p>

<p align="center">
  <em>A diff in the unified view, with word-level highlighting. The diff shown is the
  application's built-in sample document, not a commit of the sample repository, shown in the
  window of that repository.</em>
</p>

<p align="center">
  <img src="docs/design/screenshots/uncommitted-changes.png" alt="The top of the commit graph in gitMedussa: a work-in-progress row marked 2 unstaged and 2 untracked, with a snake marker whose banded tail runs down its own lane to the commit it hangs from, and the stash rows below it" width="900">
</p>

<p align="center">
  <em>The uncommitted-changes row at the top of the graph ("2 unstaged, 2 untracked"), marked by a small
  snake whose tapering, banded tail runs down its own lane to the commit it hangs from, with the
  stash rows below. The current build on the same sample repository.</em>
</p>

**Coming** (designed and approved, not built yet):

- File history and blame: who wrote this line, and when
- Committing, branches, fetch, pull and push, and staging by file, hunk or line
- Right-click actions on commits and branches (cherry-pick, revert, reset, tags), and dragging one
  branch onto another to merge or rebase
- A merge conflict tool and an interactive rebase

You can see how all of these are meant to look in the [design mockups](docs/design/mockup/README.md), and the
choices behind them are in the [design decisions](docs/design/decisions.md).

## Why it is special

**It is built to be fast, and to stay small.** Speed and low memory come before everything else,
including features. gitMedussa is written in Rust with no garbage collector and draws its own
interface on the graphics card through [GPUI](docs/architecture/decisions.md). Every iteration is
measured against fixed limits on a repository of 100,000 commits and hundreds of branches. In the
latest official run (iteration 4, on a MacBook Pro with an M1 Pro chip), the first rows of that
history appeared after a median of 211 ms and the idle application used a median of 79 MB. The fix
round's run is under "Where the project stands". The limits and every figure are in the
[benchmark results](docs/benchmarks/README.md) and in the
[roadmap](docs/roadmap.md#speed-gates-and-the-benchmark).

**Beautiful is not a finish, it is a feature.** The look is designed first and approved before it
is built: a dark interface in the spirit of the early, much-loved Git clients, redrawn with its
own palette, type and icons. See the [design decisions](docs/design/decisions.md).

**One native application for macOS and Windows.** One codebase, no browser engine inside.
Apple Silicon Macs and Windows on x64 and ARM64 are the targets. Installers for all three are
built by CI. Releases are published on the repository's Releases page from version 0.4.1 on, as
pre-releases, and they are unsigned.

**It works with the Git you have.** gitMedussa uses the Git already installed on your machine and
bundles none of its own, so it behaves like the Git you know. It talks to any remote through your
existing credentials: no sign-in, no account, no cloud.

**Free forever, and open.** gitMedussa is free and will stay free: no paid tier, no account to
create, and no feature behind a paywall. This is a promise, not a trial period. The source is
released under the GPL-3.0 licence, so you can read it, build it, change it and share it. The copy
you install is yours to keep.

**An open showcase of agentic coding.** This repository is also an experiment in how software
can be built with AI. A human maintainer sets the direction and makes every decision. AI
subagents write the code in parallel, each piece tested first and reviewed by a second agent
before it is merged. The method, and the history of every decision, is written down in the open:
see [how the project is run](CLAUDE.md) and the
[architecture decisions](docs/architecture/decisions.md).

## Inspiration

gitMedussa is inspired by the early, free versions of GitKraken (2016 to 2017), and the
[research behind that](docs/research/early-gitkraken-features-and-design.md) is in the
repository.

The name and the logo follow the same idea: where GitKraken has a kraken, gitMedussa has a Medusa
whose snakes rise upward like the branch lanes of a commit graph. The artwork is in
[docs/design/logo](docs/design/logo/).

gitMedussa is an independent project. It is not affiliated with or endorsed by GitKraken or its
makers, and uses none of their code or assets.

## Roadmap

The product is built in four milestones, each with its own iterations. Every iteration ends with
a working application and a speed measurement. The full plan is in the [roadmap](docs/roadmap.md).

| Milestone | What you get | State |
|---|---|---|
| 1. Read-only viewer | Open a repository, the commit graph, commit details, diffs, the left panel, uncommitted changes, automatic refresh, then search, a fuzzy finder, tabs, file history and blame | In progress: five of six iterations built and merged (0 to 4); fix round 0.4.1 built, waiting for the merge |
| 2. Writing | Stage, commit, create and switch branches, fetch, pull and push | Planned |
| 3. Right-click and drag-and-drop | Merge, rebase, cherry-pick, reset, stash and tags, from menus and by dragging | Planned |
| 4. Conflicts and rebase | A merge conflict tool and an interactive rebase | Planned |

## Where the project stands

*Status on 2026-12-11.*

- **Built and merged:** iterations 0 to 4. The application opens a repository, draws its history
  as a graph, shows commit details and diffs, the left panel, the uncommitted changes and stashes,
  and refreshes by itself. Refresh by hand with Cmd+R on macOS, or Ctrl+R or F5 on Windows.
  Iteration 4 (version 0.4.0) added commit search, the finder and command palette, repository
  tabs, and saved tabs and view choices. It was merged on 2026-12-11 at 04:17 UTC (pull request
  #25).
- **Built, merged and released:** the fix round, version 0.4.1 (pull request #26, merged on
  2026-12-11). It adds the About card with the version, previous and next arrows in the search box,
  a short match count in a narrow window, a restored tab that has the repository's name, and the
  workflow that publishes releases. Version 0.4.1 is published as a pre-release.
- **Speed:** the iteration 4 benchmark, run on 2026-12-10 on commit `e5b8c2b`, passed all three
  limits on the 100,000-commit test repository: first rows after a median of 211 ms and at worst
  225 ms over 10 launches (limit 350 ms), a median of 78.5 MB idle (limit 120 MB), and memory
  growth of 0.1 % over five minutes of scrolling (limit 10 %). Measured on a MacBook Pro (M1 Pro,
  16 GB); see the
  [iteration 4 results](docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md). The
  limits were lifted from 300 ms and 100 MB for iteration 4. Searching 100,000 commits for a
  common word settles in about 150 ms, and three tabs of that size open together use about 104 MB, at worst
  120 MB over three runs (both recorded, not limits: three full 100,000-commit histories).
- **Speed, fix round:** the official run of 2026-12-11 on commit `d81b4c9` passed all three
  limits: first rows after a median of 250 ms (worst 279 ms), a median of 94.5 MB idle, and memory
  growth of 2.5 %. The machine was busy at the start, and the idle memory of this application
  is either about 74 or about 90 MB from one launch to the next, so these are higher than the
  iteration 4 figures above without a change in the program; see the
  [benchmark notes](docs/benchmarks/README.md#idle-memory-is-bimodal) and the
  [fix round results](docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md).
- **Now:** iteration 5 (file history and blame, version 0.5.0) started on 2026-12-11 on the branch
  `iteration/5-history-blame`; nothing of it is built yet. The details are in the
  [roadmap](docs/roadmap.md).
- **Releases.** Version 0.4.1 is published on the repository's Releases page as a pre-release, with
  a `.dmg` for macOS and a setup program for Windows on x64 and on ARM64. Releases below 1.0.0 are
  pre-releases. The installers are unsigned, so both systems show a warning when you open them. The
  minimum system is macOS 27 on Apple Silicon, or Windows on x64 or ARM64. The Windows builds are
  built and tested by CI. The maintainer tried 0.4.1 on the Mac and on Windows on 2026-12-11 and
  reported that search works on both and the tab name works. Still untried on Windows: close and
  quit leaving no process, right-to-left and emoji text, display sleep and wake, and Stop killing
  `git.exe`.
- **Want to try it now?** Build it yourself, with
  [packaging and installers](docs/development/packaging.md) and the [guide to the code](crates/README.md).
  To run CI's macOS steps on your own Mac, see [local CI](docs/development/local-ci.md).

## Licence

[GPL-3.0](LICENSE)
