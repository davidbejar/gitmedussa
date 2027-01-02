# Roadmap

Where gitMedussa is going, what each step brought so far, and what comes next. It is for anyone who wants to understand the project's path; the detail of every step is one link away. The plan was written on 2026-12-03 from an interview with the maintainer and follows the [architecture decisions](../decisions/index.md) and the approved [design](../decisions/design/index.md).

## In short

- The product is built in four milestones. Milestone 1 is a read-only viewer: it shows a repository, its commit graph, commit details, diffs, uncommitted changes, search, tabs, file history and blame. It never changes a repository.
- Milestone 1 was built in six feature iterations (0 to 5). The last release is 0.6.2 (2026-12-31), the round after the fix round of iteration 6 (0.6.1, 2026-12-29): it moves GPUI and the other dependencies. The documentation push of 2026-12-13 is done. On 2026-12-13 the maintainer added further feature iterations to milestone 1, for features that only read. On 2026-12-15 he decided there are two: iteration 6 (version 0.6.0, built and benchmarked on 2026-12-16) and a second one (version 0.7.0, [in progress](iterations/iteration-7.md): given the go on 2027-01-01, its features not yet built). Then come one or more iterations of code review and documentation. Milestone 1 is not complete until those are done; it will be version 1.0.0.
- Each iteration is one whole feature. It runs on its own branch, its work is cut into small pieces that subagents build in parallel, every piece is reviewed by a second subagent, and the finished iteration reaches `main` through one pull request that the maintainer merges. [How the project is built](../method/overview.md) tells the method; [how an iteration runs](iteration-process.md) holds the exact steps.
- Speed outranks everything else, so every iteration is measured on a synthetic repository of 100,000 commits against three fixed gates. A missed gate means a retry, at most three attempts.

## Milestones

The product is built in four milestones. Milestone 1 ends, after its code review and documentation
iterations, with an application the maintainer tries on the Mac and in the Windows virtual machine.
The mockup screens are the approved designs in [docs/design/mockup](../design/mockup/README.md).

| Milestone | Content | Mockup screens it implements |
|---|---|---|
| 1. Read-only viewer | Open a repository. Commit graph with branches and tags. Commit details. Diff views: unified, split, inline and word-level changes. Left panel: local branches, remotes, tags and stashes, where a click jumps to the item in the graph. Uncommitted changes shown read-only: a work-in-progress row, the changed files and their diffs, no staging. Automatic refresh when the repository changes on disk (file watching, incremental, no full reload). Search and filter of commits by message, author and hash. Fuzzy finder. Repository tabs remembered between launches. File history and blame. Added on 2026-12-13, built in part (iteration 6, 0.6.0; the rest is for 0.7.0): the features listed under [Further feature iterations](#further-feature-iterations-of-milestone-1). | Main (without the staging form), Diff, History, Finder (read-only commands) |
| 2. Writing | Stage, commit, create and switch branches, fetch, pull, push. | Main (staging area and commit form) |
| 3. Right-click and drag-and-drop | Merge, rebase, cherry-pick, reset, stash and tags, from menus and by dragging. | Menus |
| 4. Conflicts and rebase | Merge conflict tool and interactive rebase. | MergeTool, Rebase |

File history and blame were first placed in milestone 4 and moved into milestone 1: they only read.
On 2026-12-13 the maintainer placed more features in milestone 1 for the same reason
([ADR-0125](../decisions/adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)).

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
| Iteration 6: compare commits, hide and solo, graph keys (released 2026-12-16) | 0.6.0 | A diff between selected commits, hiding and soloing branches, the keys of the graph and avatar hovers; all three gates passed (first rows worst 273 ms, idle 79.4 MB, growth 1.0 %). | [Iteration 6](iterations/iteration-6.md) |
| Fix round 0.6.1 (released 2026-12-29) | 0.6.1 | A right-click menu on a commit row with Hide and Solo, the two faults new in 0.6.0 fixed, labels cut in the middle, the status bar count of shown commits, five 90-second scroll launches per benchmark run; all three gates passed (first rows worst 220 ms, idle 80.1 MB, growth -4.9 %). | [Fix round 0.6.1](iterations/fix-round-0-6-1.md) |
| Round 0.6.2 (released 2026-12-31) | 0.6.2 | GPUI from a pinned commit of its new repository and the other dependencies upgraded; no behaviour changes; all three gates passed (first rows worst 228 ms, idle 94.0 MB, 17 % above 0.6.1 because of a third window drawable, growth -4.1 %). | [Round 0.6.2](iterations/round-0-6-2.md) |

## What comes next

The documentation push (decided 2026-12-13: a new README and this documentation site, with no change to the application and no new version) is done: pull request 30 was merged on 2026-12-13. What follows, in this order (decided 2026-12-13, [ADR-0125](../decisions/adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)):

1. **Two further feature iterations of milestone 1.** They build the features listed in the next section. The first is [Iteration 6](iterations/iteration-6.md), version 0.6.0 ([ADR-0126](../decisions/adr/0126-number-the-first-further-feature-iteration-0-6-0.md)); the second is version 0.7.0 ([ADR-0127](../decisions/adr/0127-number-the-second-further-feature-iteration-0-7-0.md)).
   Decided on 2027-01-01: iteration 7 (0.7.0) was interviewed and given the go; [its page](iterations/iteration-7.md) holds the plan. It is in progress; its features are not built yet. The older open rows of iterations 2 to 5 go to a fix round 0.7.1.
   Decided on 2026-12-16 and 2026-12-21, built and benchmarked on 2026-12-21, merged as pull request 38 and released on 2026-12-29 (tag `v0.6.1`): the fix round of iteration 6 is version 0.6.1 ([ADR-0130](../decisions/adr/0130-fix-round-0-6-1-and-its-scope.md), [Fix round 0.6.1](iterations/fix-round-0-6-1.md)). It fixes the two faults new in 0.6.0 (a column line drawn through the summary of the "Uncommitted changes" row in the wide layout, and the faint closed-eye icon on a hidden branch's row in the branches panel; [Iteration 6, "Seen on the real window"](iterations/iteration-6.md)) and adds a right-click menu on a commit row with Hide and Solo, labels cut in the middle, a status bar count of shown commits of the total, and five scroll launches of 90 seconds per benchmark run beside the 300-second one. All three gates passed (first rows worst 220 ms, idle 80.1 MB, growth -4.9 %); [the outcome](iterations/fix-round-0-6-1.md) lists what got slightly worse and the open questions. The other open questions of iteration 6 move to the interview of iteration 7 (0.7.0).
   Decided on 2026-12-29: round 0.6.2, the second round on iteration 6, moves GPUI to a pinned commit of its new repository and upgrades the other dependencies, with no behaviour change ([ADR-0132](../decisions/adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md), [Round 0.6.2](iterations/round-0-6-2.md)). It was built and benchmarked on 2026-12-30, merged as pull request 39 and released on 2026-12-31 (tag `v0.6.2`). All three gates passed, and idle memory is 17 % above 0.6.1 (94.0 against 80.1 MB); [the outcome](iterations/round-0-6-2.md#round-062-outcome) lists its questions and the maintainer's answers.
2. **Code review and documentation iterations** (decided 2026-12-06): one or more, their number and content decided in an interview. One task is a security pass that decides the threat model for reading a repository (2026-12-08), and the documentation includes a list of known issues and limitations. The decisions are on [this page](iterations/code-review-and-documentation.md).
3. **Trying milestone 1.** After the review and documentation iterations, the maintainer tries the application on the Mac and in the Windows virtual machine, and only then is milestone 2 planned.
4. **Version 1.0.0.** Milestone 1 becomes version 1.0.0 after the security and code reviews, as before.

The later milestones are outlined below and are detailed after milestone 1, when its lessons are known.

## Further feature iterations of milestone 1

Decided by the maintainer on 2026-12-13, and split into two iterations on 2026-12-15. These features only read, the same reason that moved file history and blame into milestone 1. Each has its own record, with the version of early GitKraken it comes from. The plan of the first is on the [Iteration 6](iterations/iteration-6.md) page.

**Iteration 6, version 0.6.0** (the graph):

| Feature | Record |
|---|---|
| A diff between two or more commits selected in the graph: one diff from the oldest to the newest | [DES-0137](../decisions/design/0137-multi-commit-diff-in-milestone-1.md), [DES-0156](../decisions/design/0156-multi-selection-and-comparison.md) |
| Hide or solo a branch in the graph, with "Show all" | [DES-0138](../decisions/design/0138-hide-and-solo-branches-in-milestone-1.md) |
| Graph keys: J and K, and jumps to the first and the last commit | [DES-0139](../decisions/design/0139-graph-keys-in-milestone-1.md) |
| The author's name, and the co-authors, on hovering an avatar | [DES-0140](../decisions/design/0140-author-name-on-avatar-hover-in-milestone-1.md), [DES-0153](../decisions/design/0153-co-authors-in-tooltip-and-details.md) |
| Arrow keys that move between the files of a commit | [DES-0141](../decisions/design/0141-arrow-keys-between-files-in-milestone-1.md) |
| The building that follows from the open records settled on 2026-12-15: divider lines, panel sizes of 210 and 330, the one-column graph's edge and labels column, a tiny snake for a stash, blame bands from the graph lane and a gutter of 248 points | [DES-0074](../decisions/design/0074-open-twelfth-snake-lane.md), [DES-0115](../decisions/design/0115-open-blame-colours-by-commit.md), [DES-0130](../decisions/design/0130-open-blame-gutter-default-width.md), [DES-0131](../decisions/design/0131-open-edge-double-click-resets-both.md), [DES-0132](../decisions/design/0132-open-compact-layout-header.md), [DES-0133](../decisions/design/0133-open-divider-look.md), [DES-0148](../decisions/design/0148-open-default-window-layout.md), [DES-0151](../decisions/design/0151-one-column-graph-edge-and-labels-column.md), [DES-0155](../decisions/design/0155-stash-marker-tiny-snake.md) |

**The second iteration, version 0.7.0** ([ADR-0127](../decisions/adr/0127-number-the-second-further-feature-iteration-0-7-0.md)). The plan is on the [Iteration 7](iterations/iteration-7.md) page. It was interviewed and given the go on 2027-01-01, and is in progress on the branch `iteration/7-files-zoom-copy`. Merged there so far: the records, the move to Rust edition 2024 with let chains, the benchmark tools (the chart note, and the tooling for the same-day baseline, whose run is still owed), the third-party notices with `cargo deny`, and the change that makes tests wait for the event they need. The features are not built yet.

| Feature | Record |
|---|---|
| "View all files" of a past commit or a stash (the whole tree) | [DES-0142](../decisions/design/0142-view-all-files-in-milestone-1.md) |
| Tab width 2, 4 or 8, for diffs, the File view and blame | [DES-0143](../decisions/design/0143-diff-tab-width-in-milestone-1.md) |
| Text selected by mouse and copied, in the File view, blame and diffs | [DES-0144](../decisions/design/0144-copy-selection-from-file-view-in-milestone-1.md) |
| Interface zoom, up to 200 % where the open panels fit, from 70 % if feasible, else 100 % (the lower limit is the main agent's reading of the maintainer's sentence) | [DES-0145](../decisions/design/0145-interface-zoom-in-milestone-1.md), [ADR-0137](../decisions/adr/0137-zoom-scales-the-panels-not-the-window.md) |
| The window's size remembered between launches (not its position) | [DES-0146](../decisions/design/0146-window-size-and-position-remembered-in-milestone-1.md) |
| "Open file" and "Show in Finder" in a file's right-click menu, with a question before a file that may run is opened (this amends [DES-0099](../decisions/design/0099-history-ways-in.md)) | [DES-0147](../decisions/design/0147-open-file-and-show-in-finder-in-milestone-1.md), [DES-0167](../decisions/design/0167-ask-before-opening-a-file-that-may-run.md) |
| The "Uncommitted changes" row as the newest end of a multi-selection, with gaps allowed | [DES-0137](../decisions/design/0137-multi-commit-diff-in-milestone-1.md) |
| Hide and Solo for tags, and commits that nothing shown reaches hidden too | [DES-0161](../decisions/design/0161-hide-and-solo-also-hide-unreachable-commits.md), [DES-0162](../decisions/design/0162-hide-and-solo-for-tags.md) |
| A right-click also selects the row; a tooltip on a cut label; a green Solo icon in menus | [DES-0163](../decisions/design/0163-right-click-selects-the-row.md), [DES-0165](../decisions/design/0165-tooltip-on-a-cut-label.md), [DES-0166](../decisions/design/0166-solo-icon-tinted-green-in-menus.md) |

It also fixes six known interface faults of 0.6.x (the grey message of a selected merge commit, the loud chip of the checked-out branch, an avatar over the column line, a chip cut at its end in the details panel, the left panel not dimmed behind the finder, a stash's file without counts) and the avatar tooltip at 125 % and 175 % display scaling.

Beside the features it holds, partly from the answers of 2027-01-01 to the open questions of [round 0.6.2](iterations/round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer): the move of the workspace to Rust edition 2024 with its formatting, as the first code package (decided on 2026-12-30; [ADR-0132](../decisions/adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md), [ADR-0133](../decisions/adr/0133-rust-edition-2024-first-package-of-0-7-0.md)); a third-party notices file in the installers and a `cargo deny` job (advisories and licences) in CI, with `unicode-properties`' Unicode-3.0 licence named on a documentation page ([ADR-0134](../decisions/adr/0134-third-party-notices-file.md), [ADR-0135](../decisions/adr/0135-check-licences-and-advisories-with-cargo-deny.md)); a note on 0.6.2's idle memory in the generated benchmark chart and table, which is a small tools change, test first; the comparison of a picture from the changed screenshot rig, made with 0.7.0's pictures; stable timing-sensitive tests; guide pages for each feature and every picture retaken; and benchmark figures recorded without a new gate ([ADR-0136](../decisions/adr/0136-record-the-0-7-0-figures-without-a-new-gate.md)).

Left out: the points kept as built ([DES-0168](../decisions/design/0168-parked-points-kept-as-built.md)); two known issues, the snake head missing on the "Uncommitted changes" row in the narrow graph and 1-point lines at Windows 125 % and 150 %; a purpose field for silent reads and changes to the benchmark's retry and launch order. The older open rows of iterations 2 to 5 go to a fix round 0.7.1.

The questions that were open about this are settled. The default window's layout ([DES-0148](../decisions/design/0148-open-default-window-layout.md)): the default panels become 210 and 330 points, which leaves a centre of 740 points, and the window stays 1,280 points wide. How many iterations there are and their versions: two, 0.6.0 and 0.7.0. The other open records of version 0.5.1 are settled too; the one that stays open is DES-0150, below.

Asked whether a subagent should record the matters of 2026-12-31 on a documentation branch and open one pull request, the maintainer answered that day: "2. yes, let's put this as part of 0.7.0 scope, so basically this is advanced work for 0.7.0". The main agent's reading: those records (the [shaders comparison](../benchmarks/shaders-comparison.md) and its decision, the manual test of 0.6.2, and the maintainer's words on the "No branch" row) count as work of iteration 0.7.0 done ahead of it. No version changes (`main` stays at 0.6.2), and 0.7.0 itself has not been interviewed or started. (So on 2026-12-31. It was interviewed and given the go on 2027-01-01.)

## Read-only features placed after milestone 1

Decided by the maintainer on 2026-12-13, with no milestone or iteration chosen ([DES-0149](../decisions/design/0149-read-only-features-after-milestone-1.md)):

- Label icons that show whether a branch is local, remote or both.
- Tag folders: tags split into folders at `/`.
- The external diff tool (Cmd/Ctrl+D).
- The search prefixes `sha:`, `message:`, `author:` and `email:`.
- A shortcuts overview (Cmd/Ctrl+/).
- A key to focus the left panel's filter.
- The details panel pinned to the bottom of the window.
- A settings screen.
- Copy branch name.
- Open the remote in a web browser. This starts another program, the browser.
- Open a terminal. This starts another program, the terminal.

An idea, not a decision: the maintainer raised the possibility of opening an AI coding tool beside the terminal ("like codex or grok build, or claude code, or something like that"). It is not part of milestone 1, and nothing about it is decided ([DES-0150](../decisions/design/0150-open-ai-coding-tool-beside-the-terminal.md)).

Not decided: localised dates. These decisions stand unchanged: the search does not look in the message body ([DES-0080](../decisions/design/0080-search-fields.md)), there is no image preview ([DES-0025](../decisions/design/0025-binary-files-sizes-and-hashes.md)), the theme is dark only ([DES-0011](../decisions/design/0011-dark-theme-only.md)), submodules are not in the vision ([DES-0008](../decisions/design/0008-not-in-the-vision.md)), and syntax colouring is for a later milestone ([ADR-0031](../decisions/adr/0031-leave-syntax-colouring-out-of-milestone-1.md)).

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
