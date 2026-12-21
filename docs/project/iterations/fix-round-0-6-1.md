# Fix round 0.6.1

The fix round of iteration 6 (version 0.6.1) is decided and **not started**. This page holds its scope as the maintainer decided it. No branch exists, no work package has been briefed, no go has been given, and nothing on this page is built. When the round is done, its plan and outcome report are added here, as for [fix round 0.5.1](fix-round-0-5-1.md).

*Section names in this text, such as "Iteration 6", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*

**Goal.** Fix the faults the maintainer found when trying 0.6.0 by hand on 2026-12-16, close the open questions of [Iteration 6](iteration-6.md) that he decided on 2026-12-21, and make the benchmark's scroll figures steadier.

**Decisions of 2026-12-16 and 2026-12-21.** The maintainer decided these in conversation and in the question dialog. The full record is in [ADR-0130](../../decisions/adr/0130-fix-round-0-6-1-and-its-scope.md) and the records it links.

- Version: this round is 0.6.1 (decided 2026-12-16). Nothing is released until the maintainer says so.
- **A right-click menu on a commit row** with Hide and Solo for the branches at that commit (2026-12-16: "ok, put this then into 0.6.1 fixes round"; [DES-0157](../../decisions/design/0157-right-click-menu-on-a-commit-row.md)). With several branches on the commit: a flat list, one `Hide <branch>` and one `Solo <branch>` line per branch, for up to four branches; with five or more, one line per branch that opens a submenu with Hide and Solo. Then "Show all". On a row with no branch the menu opens with the same shape: Hide and Solo greyed out, the line "This commit has no branch", and "Show all" active only when something is hidden.
- **Details panel, commit with no branch:** a dimmed eye and viewfinder stay where the label chips normally are, with the tooltip "This commit has no branch" ([DES-0158](../../decisions/design/0158-details-panel-commit-with-no-branch.md)).
- **Two faults new in 0.6.0, fixed in 0.6.1:** the column line drawn through the summary ("1 unstaged") of the "Uncommitted changes" row in the wide layout, and the faint closed-eye icon on a hidden branch's row in the branches panel.
- **Cut labels in the Branch/tag column:** a long name is cut in the middle, so that the start and the ending both stay readable, for example "origin/…hide-solo" ([DES-0159](../../decisions/design/0159-cut-long-labels-in-the-middle.md)).
- **The "Co-authors" label** that wraps into "Co-" and "authors" in the details panel: fixed.
- **Stash snake heads over the dashed line** of the "Uncommitted changes" row in the one-column graph: fixed. Whether this fault is older than 0.6.0 is not settled.
- **Two older faults:** the ahead and behind counts clipped at the branches panel's right edge, and the fuzzy finder listing stashes under "BRANCHES".
- **Status bar commit count** while branches are hidden: "shown of total", for example "1,240 of 100,000 commits"; with nothing hidden it stays as today ([DES-0160](../../decisions/design/0160-status-bar-count-shown-of-total.md)).
- **Benchmark method:** a run keeps the 300-second scroll launch, which still decides the growth gate, and adds five scroll launches of 90 seconds, whose median gives the frame-timing figures ([ADR-0131](../../decisions/adr/0131-benchmark-with-several-scroll-launches-and-the-median.md)). The maintainer chose this shape on 2026-12-21 from three offered; frame timing stays a flagged figure, not a gate. The tool and the text of [how an iteration runs](../iteration-process.md) are not changed yet.
- **Screenshot rig and guide pictures:** the rig's `narrow-edge` command, which fails on a real window because its events are sent at once, is fixed as part of retaking the pictures. The `screenshot_scenes` test failure in release builds gets a short, bounded look and stays recorded if the cause is not found quickly. The guide pictures are retaken after the interface changes; the maintainer gave permission for this retake on 2026-12-21 (the application window only, with the start of the status-bar path redacted).
- **Idle memory** (+2.5 MB on 2026-12-16 against 2026-12-15): not investigated unless it is seen again.
- **The other open questions** of the outcome of iteration 6 move to the interview of iteration 7 (version 0.7.0). None is answered here.

**Not yet decided.** The work packages, the models and efforts of their subagents, the branch name, and the start. These are explained to the maintainer first, and the round starts only on his explicit go.
