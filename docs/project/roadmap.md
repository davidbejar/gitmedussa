# Roadmap

Where gitMedussa is going, what each step brought so far, and what comes next. It is for anyone who wants to understand the project's path; the detail of every step is one link away. The plan was written on 2026-12-03 from an interview with the maintainer and follows the [architecture decisions](../architecture/decisions.md) and the approved [design](../decisions/design/index.md).

## In short

- The product is built in four milestones. Milestone 1 is a read-only viewer: it shows a repository, its commit graph, commit details, diffs, uncommitted changes, search, tabs, file history and blame. It never changes a repository.
- Milestone 1 is built in six feature iterations (0 to 5), then one or more iterations of code review and documentation. The product is at version 0.5.1, the fix round of iteration 5. Milestone 1 is not complete until the review and documentation iterations are done; it will be version 1.0.0.
- Each iteration is one whole feature. It runs on its own branch, its work is cut into small pieces that subagents build in parallel, every piece is reviewed by a second subagent, and the finished iteration reaches `main` through one pull request that the maintainer merges. [How the project is built](../method/overview.md) tells the method; [how an iteration runs](iteration-process.md) holds the exact steps.
- Speed outranks everything else, so every iteration is measured on a synthetic repository of 100,000 commits against three fixed gates. A missed gate means a retry, at most three attempts.

## Milestones

The product is built in four milestones. Milestone 1 ends, after its code review and documentation
iterations, with an application the maintainer tries on the Mac and in the Windows virtual machine.
The mockup screens are the approved designs in [docs/design/mockup](../design/mockup/README.md).

| Milestone | Content | Mockup screens it implements |
|---|---|---|
| 1. Read-only viewer | Open a repository. Commit graph with branches and tags. Commit details. Diff views: unified, split, inline and word-level changes. Left panel: local branches, remotes, tags and stashes, where a click jumps to the item in the graph. Uncommitted changes shown read-only: a work-in-progress row, the changed files and their diffs, no staging. Automatic refresh when the repository changes on disk (file watching, incremental, no full reload). Search and filter of commits by message, author and hash. Fuzzy finder. Repository tabs remembered between launches. File history and blame. | Main (without the staging form), Diff, History, Finder (read-only commands) |
| 2. Writing | Stage, commit, create and switch branches, fetch, pull, push. | Main (staging area and commit form) |
| 3. Right-click and drag-and-drop | Merge, rebase, cherry-pick, reset, stash and tags, from menus and by dragging. | Menus |
| 4. Conflicts and rebase | Merge conflict tool and interactive rebase. | MergeTool, Rebase |

File history and blame were first placed in milestone 4 and moved into milestone 1: they only read.

The command palette in the Finder mockup also lists commands that write, such as stage all, discard,
stash, pop stash and fetch. Each of those arrives with the milestone that adds the action.

Syntax colouring in diffs is not in milestone 1. It is a later milestone, and it is measured against
the memory budget before it is adopted.

The probe code under `spikes/` is reference only. The product starts clean and test-first.

## What each iteration brought

The list with every version and date is in the [list of iterations](iterations/index.md). Each page holds the plan and the full outcome report of its round.

| Step | Version | What it brought | Report |
|---|---|---|---|
| Iteration 0: foundations | none | A project that builds, tests and packages itself on macOS, Windows x64 and Windows ARM64, with unsigned installers from CI, and the tooling for many subagents at once. | [Iteration 0](iterations/iteration-0.md) |
| Iteration 1: open a repository and the commit graph | none | Open a repository and see its history as a graph at 100,000 commits, with branch and tag labels, authors and avatars. Passed the three speed gates. | [Iteration 1](iterations/iteration-1.md) |
| Iteration 2: commit details and the diff views | none | Select a commit and see what it changed: unified, split and inline diffs with word-level changes. The long-lived `git` process arrives here. | [Iteration 2](iterations/iteration-2.md), [fix round](iterations/fix-round-iteration-2.md) |
| Iteration 3: left panel, uncommitted changes, automatic refresh | 0.3.0 | Branches, tags and stashes in a left panel, the uncommitted changes as a work-in-progress row, and a view that follows the repository on disk without a reload. | [Iteration 3](iterations/iteration-3.md), [fix round 0.3.1](iterations/fix-round-iteration-3.md) |
| Iteration 4: search and filter, fuzzy finder, repository tabs | 0.4.0 | Search commits by message, author and hash, a finder and command palette, and repository tabs remembered between launches. | [Iteration 4](iterations/iteration-4.md) |
| Fix round 0.4.1 | 0.4.1 | Versions and the release workflow, plus three fixes found after iteration 4. | [Fix round 0.4.1](iterations/fix-round-0-4-1.md) |
| Iteration 5: file history and blame | 0.5.0 | The history of one file, and blame: for each line, the commit and author that last changed it. | [Iteration 5](iterations/iteration-5.md) |
| Fix round 0.5.1 | 0.5.1 | Resizable and collapsible panels with saved sizes, "Show blame" from the diff, a lesser snake head on stash rows, and a trim of the allocations of a redraw. | [Fix round 0.5.1](iterations/fix-round-0-5-1.md) |

## What comes next

1. **Code review and documentation iterations** (decided 2026-12-06): one or more, their number and content decided in an interview once iteration 5 is done. One task is a security pass that decides the threat model for reading a repository (2026-12-08), and the documentation includes a list of known issues and limitations. The decisions are on [this page](iterations/code-review-and-documentation.md).
2. **The documentation push** (decided 2026-12-13): a new README and this documentation site, with no change to the application and no new version.
3. **Trying milestone 1.** After the review and documentation iterations, the maintainer tries the application on the Mac and in the Windows virtual machine, and only then is milestone 2 planned.

The later milestones are outlined below and are detailed after milestone 1, when its lessons are known.

## Milestones 2 to 4

These are in outline only and are detailed after milestone 1, when its lessons are known.

Optimisation round, to be considered for milestone 2 or 3 (decided 2026-12-08): the faster path
for a labels-only change (labels at once, verify afterwards; about 0.6 s on 100,000 commits today)
and the signal-to-view times (edit about 350 ms, new branch about 960 ms, commit about 935 ms,
manual refresh about 605 ms), which are left as they are for now.

**Milestone 2** adds writing: staging, commit, create and switch branches, fetch, pull and push.
Push and pull handle credentials, so the Opus rule for sensitive code applies heavily from here
on.

**Milestone 3** adds the right-click menus and drag-and-drop for merge, rebase, cherry-pick, reset,
stash and tags. Reset, discard and force push are destructive, so they follow the same rule.

**Milestone 4** adds the merge conflict tool and interactive rebase, the two largest pieces of
interface after the graph.


## The gates in brief

The data is a synthetic repository of 100,000 commits, on the maintainer's Mac.

| Gate | Limit |
|---|---|
| First rows drawn, warm start | under 350 ms |
| Idle memory | under 120 MB |
| Memory growth after five minutes of scrolling | under 10% |

If a gate is missed, the iteration is retried, and each attempt's figures and what was tried are recorded. After three failed attempts the figures for that iteration become recorded, not gated, and the maintainer decides what to do. The limits were 300 ms and 100 MB until 2026-12-10, when the maintainer lifted them. The full text, with the conditions of a run, is in [how an iteration runs and the speed gates](iteration-process.md#speed-gates-and-the-benchmark). The figures themselves are in [Performance](../performance/overview.md).

## Known risks carried in

- GPUI ships few ready-made parts and is documented mostly by its source. The probe built its own
  text input, menus, scrollbar and diff view.
- Frame timing in the probe was below the original marks. It is recorded each iteration but does not
  gate.
- Windows was only smoke-tested, never measured. Windows numbers from the virtual machine are
  indicative only.
- Parallel subagents on one machine are unproven here.
- Unsigned installers trigger operating-system warnings on both systems.


## Where the rest of the old roadmap went

The roadmap used to be one file of about 2,950 lines. It is now split, and nothing was removed: see the [source map](roadmap-source-map.md). The old address, [docs/roadmap.md](../roadmap.md), is kept and points to the new pages. The table of open points and proposals is on its [own page](open-points.md).
