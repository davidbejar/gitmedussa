# Iterations and fix rounds

One page for each iteration and each fix round of the project, with its version, the date of its report and one line on what it was. It is for anyone who wants the full record of a step: each page holds that round's plan and its outcome report, whole, as they stood in the old roadmap. The short story is in the [roadmap](../roadmap.md).

An iteration is one whole feature. A fix round follows an iteration: the maintainer tries the result by hand, and the round fixes what was found. Iterations 0 to 2 carry no version. Iteration 3 and its fix round are called 0.3.0 and 0.3.1 in retrospect, and nothing in the past was re-tagged. The product carries real versions from 0.4.0.

| Page | Version | Report dated | In one line |
|---|---|---|---|
| [Iteration 0: foundations](iteration-0.md) | none | 2026-12-03 | CI on three targets, unsigned installers, the parallel-work tooling and the trial of a component library. |
| [Iteration 1: open a repository and the commit graph](iteration-1.md) | none | 2026-12-04 | The graph of a repository of 100,000 commits, with labels, authors and avatars. |
| [Iteration 2: commit details and the diff views](iteration-2.md) | none | 2026-12-05 | Commit details and the unified, split and inline diff views with word-level changes. |
| [Fix round after iteration 2](fix-round-iteration-2.md) | none | 2026-12-05 | Seven packages for what the maintainer found by hand. |
| [Iteration 3: left panel, uncommitted changes, automatic refresh](iteration-3.md) | 0.3.0 | 2026-12-09 | The left panel, the work-in-progress row, and a watcher that refreshes the view. |
| [Fix round after iteration 3](fix-round-iteration-3.md) | 0.3.1 | 2026-12-10 | Ten packages: the snake marker, a collapsible details panel, the GPUI pin moved. |
| [Iteration 4: search and filter, fuzzy finder, repository tabs](iteration-4.md) | 0.4.0 | 2026-12-11 | Search, the finder and command palette, and tabs that survive a restart. |
| [Fix round 0.4.1](fix-round-0-4-1.md) | 0.4.1 | 2026-12-11 | Versions and a release workflow, an About box, and three fixes. |
| [Iteration 5: file history and blame](iteration-5.md) | 0.5.0 | 2026-12-12 | The history of a file and blame, with a right-click menu on a file. |
| [Fix round 0.5.1](fix-round-0-5-1.md) | 0.5.1 | 2026-12-13 | Draggable dividers, collapsible side panels, Show blame from the diff, and an allocation trim. |
| [Iteration 6: compare commits, hide and solo, graph keys](iteration-6.md) | 0.6.0 | 2026-12-16 | Comparing selected commits, hiding and soloing branches, the keys of the graph and avatar hovers. Released on 2026-12-16 (tag `v0.6.0`); the scroll frame times were slower than in 0.5.1 and flagged. |
| [Fix round 0.6.1](fix-round-0-6-1.md) | 0.6.1 | 2026-12-21 | Released on 2026-12-29: a right-click menu on a commit row, the two faults new in 0.6.0, cut labels, the status bar count, and five 90-second scroll launches per benchmark run. All three gates passed (first rows worst 220 ms, idle 80.1 MB, growth -4.9 %). |
| [Round 0.6.2](round-0-6-2.md) | 0.6.2 | 2026-12-30 | Released on 2026-12-31 (tag `v0.6.2`): GPUI from a pinned commit of its new repository and the other dependencies upgraded; no behaviour changes. All three gates passed (first rows worst 228 ms, idle 94.0 MB, 17 % above 0.6.1, growth -4.1 %). |
| [Iteration 7: view all files, zoom, copy](iteration-7.md) | 0.7.0 | no report yet | In progress on `iteration/7-files-zoom-copy`: interviewed and given the go on 2027-01-01. Merged so far: the records, edition 2024 with let chains, the benchmark tools, the notices with `cargo deny`, and tests that wait for the event they need; the features are not built yet. |
| [After iteration 5: code review and documentation](code-review-and-documentation.md) | none | 2026-12-06 to 2026-12-13 | The decisions about the review iterations and the documentation push. |

Other pages of the project record:

- [Roadmap](../roadmap.md), the short plan.
- [How an iteration runs, and the speed gates](../iteration-process.md).
- [Open points and proposals](../open-points.md).
- [Source map](../roadmap-source-map.md), which says where every part of the old roadmap went.
