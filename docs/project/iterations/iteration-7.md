# Iteration 7: view all files, zoom, copy

Iteration 7 is the second further feature iteration of milestone 1, version 0.7.0. This page holds its plan and what has changed since. **It is in progress on the branch `iteration/7-files-zoom-copy`.** Merged there so far: the records, the move to Rust edition 2024 with let chains (P1, P1b), the benchmark tools (the chart note, and the tooling for the same-day baseline, whose run is still owed) (P9a), the third-party notices with `cargo deny` (P8), and the change that makes tests wait for the event they need (P2). The features are not built yet.

*Section names in this text refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*

**Interview.** On 2027-01-01, in the question dialog, after pull request 41 was merged (`main` `56274fce`, version 0.6.2). It was closed the same day. The scope decided before it stands: the features listed in the [roadmap](../roadmap.md#further-feature-iterations-of-milestone-1), Rust edition 2024, and the work that came out of the [open questions of round 0.6.2](round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer).

**Go.** Given on 2027-01-01, for the plan as explained. One go covers this iteration and nothing beyond it: no merge into `main`, no tag.

**Records.** The maintainer chose "First package of the iteration branch" for recording the interview, with no documentation pull request beforehand.

**Branch.** `iteration/7-files-zoom-copy`, cut from `main` at `56274fce`, with work branches `it7/p<n>-<name>`, each in its own worktree.

## What it holds

The quoted words below are the labels of the options the maintainer chose. They were not always the recommended option. The text that follows from an answer is the text of the chosen option in the main agent's words, not the maintainer's.

### Features

| Feature | Record |
|---|---|
| "View all files": a switch above the file list, folders read one by one on click, for past commits and stashes; a click on an unchanged file shows it as it was | [DES-0142](../../decisions/design/0142-view-all-files-in-milestone-1.md) |
| Tab width 2, 4 or 8 (default 4), from the diff option bar and the command palette, for diffs, the File view and blame | [DES-0143](../../decisions/design/0143-diff-tab-width-in-milestone-1.md) |
| Text selected by mouse drag and copied, in the File view, blame and diffs, without line numbers, gutter or +/- marks | [DES-0144](../../decisions/design/0144-copy-selection-from-file-view-in-milestone-1.md) |
| Zoom in 10 % steps up to 200 %, capped where the open panels fit, and from 70 % if feasible, else 100 % (the lower limit is the main agent's reading of the maintainer's sentence); remembered; the panels scale, the window does not | [DES-0145](../../decisions/design/0145-interface-zoom-in-milestone-1.md), [ADR-0137](../../decisions/adr/0137-zoom-scales-the-panels-not-the-window.md) |
| The window's size remembered; the window is always centred and its position is not remembered | [DES-0146](../../decisions/design/0146-window-size-and-position-remembered-in-milestone-1.md) |
| "Open file" and "Show in Finder" (on Windows "Show in Explorer"), on the working-copy file, disabled if absent | [DES-0147](../../decisions/design/0147-open-file-and-show-in-finder-in-milestone-1.md) |
| Asking before a file that may run is opened | [DES-0167](../../decisions/design/0167-ask-before-opening-a-file-that-may-run.md) |
| The "Uncommitted changes" row as the newest end of a selection, with gaps allowed | [DES-0137](../../decisions/design/0137-multi-commit-diff-in-milestone-1.md) |
| Hide and Solo also hide the commits that nothing shown reaches | [DES-0161](../../decisions/design/0161-hide-and-solo-also-hide-unreachable-commits.md) |
| Hide and Solo for tags | [DES-0162](../../decisions/design/0162-hide-and-solo-for-tags.md) |
| A right-click on a commit row also selects it | [DES-0163](../../decisions/design/0163-right-click-selects-the-row.md) |
| A tooltip with the whole name on a cut label | [DES-0165](../../decisions/design/0165-tooltip-on-a-cut-label.md) |
| The Solo icon tinted green in menus | [DES-0166](../../decisions/design/0166-solo-icon-tinted-green-in-menus.md) |

### Faults

The maintainer chose "Faults in 0.7.0 too" for the six known interface faults of 0.6.x:

1. The message of the selected merge commit is grey.
2. The chip of the checked-out branch is loud.
3. An avatar crosses the column line of the graph.
4. A chip in the details panel is cut at its end.
5. The left panel is not dimmed behind the finder.
6. The file of a stash shows no plus and minus counts.

One more fault was added later in the interview: the avatar's tooltip at 125 % and 175 % display scaling, which can name the neighbouring row's author.

### Work that is not a feature

- **Rust edition 2024** and its formatting, as the first code package ([ADR-0133](../../decisions/adr/0133-rust-edition-2024-first-package-of-0-7-0.md)).
- **A third-party notices file** for the shipped crates, a file beside the program, linked from About ([ADR-0134](../../decisions/adr/0134-third-party-notices-file.md)).
- **`cargo deny`** in CI ([ADR-0135](../../decisions/adr/0135-check-licences-and-advisories-with-cargo-deny.md)).
- **A note in the generated benchmark chart and table** on 0.6.2's idle memory, and **a picture from the changed screenshot rig** compared with a published one (both decided with the answers on [round 0.6.2](round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer)). The note is built (P9a): a mark in the chart and the table, with its text under both, and beside it the tooling for the same-day baseline. The same-day baseline run itself (0.6.2 beside 0.7.0) is still owed and comes with the 0.7.0 benchmark. The picture is still owed.
- **The timing-sensitive tests** were to be stabilised. P2 is merged: tests wait for the event they need. Some limits [stay looser](#work-packages-planned), which is an open question.
- **Guide and pictures:** "Guide pages for each feature; retake every picture". The pictures are taken in one screen session at the end, at 100 % zoom, with the path redacted; the session needs the maintainer's word and the pointer parked.
- **Benchmark:** "Recorded figures, no new gate" ([ADR-0136](../../decisions/adr/0136-record-the-0-7-0-figures-without-a-new-gate.md)).
- **Mockups:** "No mockups; judge in the build", which was not the recommendation. Looks the maintainer dislikes go to 0.7.1.

### What is left out

- The points the maintainer left as built ([DES-0168](../../decisions/design/0168-parked-points-kept-as-built.md)).
- "Long names cut in the middle" in the row menu: closed as already built in 0.6.1 ([DES-0164](../../decisions/design/0164-row-menu-long-names-cut-in-the-middle.md)).
- The two faults offered and not chosen, which stay known issues: no snake head on the "Uncommitted changes" row in the narrow graph, and 1-point lines at Windows 125 % and 150 %.
- The technical points not chosen: a purpose field for the silent reads, and the benchmark's retry of a stalled launch and the order of its launches.
- The older open rows of iterations 2 to 5 in the [open points](../open-points.md): "In a fix round 0.7.1". They are asked then.

## Work packages (planned)

| Package | What it is | Writer | Reviewer |
|---|---|---|---|
| P0 | The records of the interview | Sonnet, medium | Sonnet, medium |
| P1 | Rust edition 2024, the formatting in its own commit; merged | Opus, high | Opus, high |
| P1b | Let chains at the 54 places the lint `collapsible_if` asks for, and the lint back on; added on 2027-01-01; merged | Sonnet, high | Opus, high |
| P2 | Stable timing-sensitive tests: tests wait for the event they need; test code only; merged as `e88690a2` | Sonnet, high | Sonnet, high |
| P3 | The reader of a commit's tree | Opus, medium | Sonnet, high |
| P4 | The "Uncommitted changes" end of a selection | Opus, high | Sonnet, high |
| P5 | Hide and Solo: tags and unreachable commits | Opus, high | Opus, high |
| P6 | Zoom | Opus, high | Sonnet, high |
| P7 | The window's size | Sonnet, medium | Sonnet, medium |
| P8 | Notices file, `cargo deny` and the About link: `THIRD-PARTY-NOTICES.txt` in the three installers, a [page](../../security/third-party-software.md) naming the build-only crates, and the Dependencies workflow; merged | Sonnet, high | Sonnet, high |
| P9a | Benchmark tools: a note on a gate figure, written for 0.6.2's idle memory, and the [same-day baseline](../../performance/method.md), compared on medians; merged | Sonnet, high | Sonnet, medium |
| P9b | Measuring the new features, after P10 and P6; staffed as P9a, by the main agent's plan of 2027-01-02 | Sonnet, high | Sonnet, medium |
| P10 | The interface of "View all files" | Sonnet, high | Sonnet, high |
| P11 | Tab width | Sonnet, medium | Sonnet, medium |
| P12 | Selecting and copying text | Opus, high | Sonnet, high |
| P13 | "Open file" and "Show in Finder" | Opus, high | Opus, high |
| P14 | Menus and tag controls | Sonnet, high | Sonnet, high |
| P15 | The six interface faults and the avatar tooltip fault | Sonnet, medium | Sonnet, medium |
| P16 | The guide | Sonnet, medium | Sonnet, medium |
| P17 | The pictures | Sonnet, high | Sonnet, medium |
| P18 | The benchmark, with a 0.6.2 baseline on the same day, about 75 minutes on mains power | Main agent alone | none |
| P19 | The close: version 0.7.0 and the pull request into `main` | Sonnet, medium | Sonnet, medium |

Recorded on 2027-01-01: the models of P16, P17 and P19 are as in the table, and P18 is run by the main agent alone, with no reviewer. The avatar tooltip fault at fractional display scaling (125 % and 175 %) was first put in P6, zoom; by the main agent's arrangement it moved to P15, because it does not depend on zoom.

**What P2 loosened.** P2 changed test code only. Some time limits stay looser than before:

- The watcher tests' thread slack is 10, was 2. Threads are counted on macOS only.
- The bounds on dropping a worker or a reader while a run hangs or a diff is computed are 150 ms, were 50 ms.
- In the details worker's test, two waits (an answer past a hung commit read, and a request after a panic) are 30 s, were 5 s.
- In the file diff worker's test, `PROMPT` (an answer that comes while another run hangs) is 30 s, was 3 s. The same limit in the worker's compute tests is 30 s, was 3 s.
- The drop of a healthy object reader is bounded at 5 s, was 2 s. The short wait of the file history's pump is bounded at 2 s, was 300 ms.
- The left panel's silence test no longer runs the product's 3 s budget for the counts: it uses 120 s. A unit test, older than P2, still pins the default.
- The time budget in the test of the tracking batches is 6 s, was 1.5 s.
- The silence tests set longer periods: 2 s, was 1 s, for the user's command; 4 s, was 2 s, for a refresh (6 s, was 3 s, in `refresh_silence.rs`). They answer "Stop" only for the command they left silent. `refresh_silence.rs` no longer requires the first question to be about `status`.
- The real `pause` test of the watcher also accepts a signal that comes after `resume`.
- Other waits that only guard against a hang were raised, to 30, 60 or 120 s.

On Windows the merged code has one CI pass on each runner. The reviewer of P2 reported that it was not run under load there. The five silence tests of the application run on Unix only, as before P2. How a test waits is described in [testing](../../development/testing.md#how-a-test-waits).

P1 and P13 are the sensitive code of the iteration: P13 because of the file it hands to the system, and P1 because the maintainer chose "Also the edition 2024 move". P1b is part of that move; its writer was Sonnet and its reviewer Opus.

## Order

P0, then P1, then P1b, then P2, each alone. The plan of 2027-01-01 then had three lanes, each strictly one package at a time, with at most three writers at once, and P6, zoom, alone after the lanes. On 2027-01-02 the main agent's plan replaced the lanes with [six waves](#2027-01-02-six-waves-instead-of-three-lanes). The lanes were:

| Lane | Order |
|---|---|
| Graph | P5, P4, P14, P15 |
| Settings and text | P7, P11, P12 |
| Files | P3, P10, P13 |

In that plan, P8 and P9 ran whenever a slot was free, and the About link of P8 waited until the settings and text lane was idle. P8 and P9a are now merged.

## Changes to the order

- **P1b added.** P1 left one question open: whether the code adopts let chains, which Clippy asks for from edition 2024. On 2027-01-01 the maintainer decided to rewrite the places in one mechanical, reviewed commit and to turn the lint back on, before the feature packages. That is P1b, after P1 and before P2 ([ADR-0133](../../decisions/adr/0133-rust-edition-2024-first-package-of-0-7-0.md#later-decision-2027-01-01)).
- **Two builds at once.** Two builds or test runs at once is the rule, and three only when the main agent is certain that the packages share no code. This is the maintainer's amendment of 2027-01-01 to [ADR-0034](../../decisions/adr/0034-work-in-parallel-in-separate-worktrees.md#later-decision-2027-01-01), in their own words: "two builds at once when is safe, up to three if it is without any doubt and shade of risk that there won't be changes to the same code / methods / class/ etc... fable is the best to judge that."
- **Zoom.** On 2027-01-01 a read-only probe found that the pinned GPUI has no zoom of the interface: its rem size scales only lengths given in rems, and the product gives its sizes in fixed pixels (about 774 literals in 54 files). The minimum widths of the panels total 820 points, so at the smallest window open panels stop fitting above about 120 %. Later the same day the maintainer decided: a zoom factor in the product, no patch to GPUI, zoom stays in 0.7.0, capped where the open panels fit ([DES-0145](../../decisions/design/0145-interface-zoom-in-milestone-1.md#later-decision-2027-01-01)). P6 runs alone after the other feature lanes.
- **Drag selection in tests.** The same probe found that GPUI's test platform gives every character the same width. Tests of selection by dragging are therefore predictable, and real glyph widths are left to the manual test.

### 2027-01-02: six waves instead of three lanes

A read-only mapping of the files found that two packages in different lanes, P4 (the "Uncommitted changes" end of a selection) and P10 ("View all files"), would change the same details-panel code and the same wiring function. The three lanes are therefore replaced by six waves. Each wave is cut from the iteration branch only after the previous one has merged. This order is the main agent's plan, told to the maintainer on 2027-01-02.

| Wave | Packages |
|---|---|
| 1 | P5, the hide and solo rule (engine only); P7, the window's size; P3, the tree reader |
| 2 | P4, the "Uncommitted changes" end; P11, tab width |
| 3 | P10, "View all files"; the graph faults of P15 (faults 1, 2, 3 and 7; in the main agent's numbering, fault 7 is the avatar tooltip fault) |
| 4 | P14, menus and tag controls; P12, selecting and copying |
| 5 | P13, "Open file" and "Show in Finder"; faults 4 and 6 of P15 (and fault 5 if its fix stays out of `main_window.rs`, else after P13) |
| 6 | P6, zoom, alone |

Three packages are split:

- **P5** holds only the rule in the engine. P14 owns every menu, eye, chip and label.
- **P15** is split by the area of code each fault sits in.
- **P9** is split into P9a (merged) and P9b (measuring the new features, after P10 and P6).

The safeguards stay: named files for each brief, a fresh base, the merge check, the end check and the crossing test suites. Their wording on lanes now speaks of waves. With it, the details and stash faults of P15 are no longer among the work that gets an Opus merge check.

## Open questions for the maintainer

The seven questions raised during the iteration on 2027-01-01 were answered on 2027-01-01, the first as text and the others in the question dialog. Each answer is in its record:

| Question | Where the answer is |
|---|---|
| Zoom: the route, and what happens when the panels no longer fit | [DES-0145](../../decisions/design/0145-interface-zoom-in-milestone-1.md#later-decision-2027-01-01) |
| Long names in the row menu | [DES-0164](../../decisions/design/0164-row-menu-long-names-cut-in-the-middle.md#later-decision-2027-01-01) |
| Unreachable commits, stashes, `HEAD` and tags | [DES-0161](../../decisions/design/0161-hide-and-solo-also-hide-unreachable-commits.md#later-decision-2027-01-01), [DES-0162](../../decisions/design/0162-hide-and-solo-for-tags.md#later-decision-2027-01-01) |
| Right-click and selection | [DES-0163](../../decisions/design/0163-right-click-selects-the-row.md#later-decision-2027-01-01) |
| Shift ranges and the "Uncommitted changes" row | [DES-0156](../../decisions/design/0156-multi-selection-and-comparison.md#later-decision-2027-01-01) |
| Files that may run, and "Show in Finder" | [DES-0167](../../decisions/design/0167-ask-before-opening-a-file-that-may-run.md#later-decision-2027-01-01) |
| Zoom controls, also on Windows | [DES-0145](../../decisions/design/0145-interface-zoom-in-milestone-1.md#later-decision-2027-01-01) |

These are open:

1. **The zoom level on a change.** Whether the level is still shown briefly when it changes, now that the status bar is to show it ([DES-0145](../../decisions/design/0145-interface-zoom-in-milestone-1.md#later-decision-2027-01-01)).
2. **The looser test limits of P2** (2027-01-02). Whether the limits and bounds listed under [work packages](#work-packages-planned) are acceptable, and Windows with one CI pass and, as the P2 reviewer reported, no runs under load.

On 2027-01-02, for wave 1, the main agent took the conservative choice on three points that wait for the maintainer. Each is the main agent's choice, open until the maintainer answers:

3. **Nothing hidden.** With nothing hidden, every commit shows as today.
4. **The saved window size.** A saved size larger than the screen is reduced to fit, and a maximised state is not remembered.
5. **Tags in P5.** Tags reach no menu, eye or count until P14; the existing controls stay as today.

On 2027-01-01 the maintainer said yes to naming 0.7.1: the Versions section of `CLAUDE.md` now names 0.7.1 as the fix round after 0.7.0.

## Safeguards

The maintainer asked for less parallelism than first explained, for a check that a merge does not delete or omit another package's work, and for a test suite for zoom together with text selection. On 2027-01-02 the main agent reworded the points on lanes below for the waves.

- Each brief lists the files the package may change. The writer stops and reports if it needs one outside that list.
- A wave's packages are cut from the iteration branch only after the previous wave has merged.
- **Merge check.** After every merge that touched a file another package had already changed, a third subagent, neither the writer nor the reviewer (Sonnet at medium effort; Opus at high effort for P1, P13 and the packages that change the graph code: P5, P4, P14 and the graph faults of P15), compares the merge with both parents, explains every lost line by a commit, compares the test names before and after, and runs the full suite. With an unexplained loss the merge is not pushed and goes back to the writer.
- **End check.** Before the pull request, one Opus subagent at high effort confirms that the behaviour of each package is still on the iteration branch.
- **Crossing test suites.** In P12: selection at tab widths 2, 4 and 8, in the File view, blame and diffs; pure position arithmetic and window tests, in a file of their own. P6 adds the zoom cases to that suite: selection at 70 % (if that level is built), 100, 150 and 200 % zoom, and a zoom step with a selection held. In P6: zoom with panel widths. In P4: hidden or soloed tags with the "Uncommitted changes" end.
