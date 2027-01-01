# DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1

| Field | Value |
|---|---|
| Status | Amended by [DES-0161](0161-hide-and-solo-also-hide-unreachable-commits.md) and [DES-0162](0162-hide-and-solo-for-tags.md) |
| Date | 2026-12-13 (design decided 2026-12-15) |
| Decided by | The maintainer (the design: interview for iteration 6, 2026-12-15) |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

Early GitKraken could hide a branch, or "solo" it to show only that branch: "Han Solo mode" was already present in 0.4.1 (closed beta), and 1.7.0 moved Solo into the context menu and added a hide "eye" on hover. The left panel's header had a "Show All" link that unhid everything ([research](../../research/early-gitkraken-features-and-design.md)). In gitMedussa 0.5.1 the graph cannot be filtered to one branch ([What is not there yet](../../guide/limits.md#reading-and-finding)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

For the engine the maintainer chose between two options; see [ADR-0128](../adr/0128-hide-and-solo-with-an-index-of-visible-rows.md). For the design the record names no other alternatives; the mockups offered icon styles A, B and C, and the maintainer chose B.

## Decision

Milestone 1 gets hiding and soloing of branches in the graph, with "Show all". Branches and remotes only: not tags and not stashes. The state is not remembered across launches.

- **Where.** An eye on hover of a branch row in the left panel; the right-click items "Hide", "Solo" and "Show all" on branch rows and on graph labels, each with its icon at the left; and in the details panel each branch label of the selected commit gets its own hide and solo icons, in a labels row under the message, before the file list. The icons are style B (a closed eye for hidden, a viewfinder for solo) of the [iteration 6 mockups](../../design/mockup-iteration-6/README.md).
- **"Show all".** A thin row under the filter box in the left panel, shown only while something is hidden. (Before this the maintainer had named a link in the left panel's header; the later decision is the thin row.)
- **Hide rule.** The commits of a hidden branch go only if no other visible branch, tag or HEAD reaches them. Solo is settled (maintainer, 2026-12-15): solo just hides all the others. It marks every other local and remote-tracking branch hidden and nothing more, so the hide rule applies unchanged: tags and HEAD keep their commits visible, and a commit that a tag or HEAD reaches stays in the graph. Solo has no state of its own, and a branch created later appears visible.
- **Reading of the orchestrator, not a decision of the maintainer:** tag labels get no Hide or Solo items; the status bar says "N branches hidden".
- A jump to a hidden commit opens the dialog of [DES-0154](0154-hidden-commit-dialog.md). The engine is in [ADR-0128](../adr/0128-hide-and-solo-with-an-index-of-visible-rows.md). The benchmark records figures for hide, solo, "Show all" and the memory while branches are hidden; there is no new gate.

## Later decision (2027-01-01)

Two points above change in version 0.7.0, neither built yet:

- Commits that nothing shown reaches are hidden too ([DES-0161](0161-hide-and-solo-also-hide-unreachable-commits.md)).
- Tags can be hidden and soloed, by the same rule and controls as branches ([DES-0162](0162-hide-and-solo-for-tags.md)). This reverses "Branches and remotes only" for tags, and the reading that tag labels get no Hide or Solo items.

## Consequences

Built in iteration 6 (version 0.6.0); the design was decided in the interview of 2026-12-15 and is stated under Decision.

## As built

Built in iteration 6 (version 0.6.0). The engine is the index of visible rows of [ADR-0128](../adr/0128-hide-and-solo-with-an-index-of-visible-rows.md); the controls are:

- **Branches panel.** An eye at the right end of the row under the pointer, on local and remote branches and on a remote's own row (which hides or shows all its branches at once; `shell/left_panel`, `eye_clicked`). A hidden branch's row is dimmed and always shows a closed eye. A click on a hidden branch's row jumps nowhere. A thin row under the filter box, "1 branch hidden" or "N branches hidden" with "Show all", shows only while something is hidden.
- **Right-click menu.** "Hide" (or "Show" on a hidden branch), "Solo" and "Show all" with their icons, on branch rows of the panel and on branch labels of the graph (the full graph and the one-column graph's labels column; `shell/branch_visibility.rs`). "Show all" is greyed out while nothing is hidden. Tags, stashes and section rows get no menu, as the orchestrator's reading said.
- **Details panel.** A row of label chips under the message. A branch chip has an eye (tooltip "Hide from the graph", or "Show in the graph" when hidden) and a viewfinder (tooltip "Show only this branch"); a hidden branch's chip is dimmed; a tag chip has no icons. A commit with no branch label gets a dimmed eye and viewfinder instead ([DES-0158](0158-details-panel-commit-with-no-branch.md)).
- **Status bar.** A closed eye and "N branches hidden" while some are hidden. The finder has the command "Show all branches", enabled only while some are hidden.
- **Rules.** Hiding keeps every commit that a shown branch, a tag, a stash or `HEAD` reaches. Solo hides every other local and remote-tracking branch and keeps no state of its own, so a branch made later is shown. The labels of hidden branches are not drawn. Search looks only at the rows shown. A selected commit that gets hidden is deselected. The hidden set belongs to the tab's graph, survives a refresh and a rebuild, drops a deleted branch, and is empty again after a new load (a tab opened); it is not saved across launches.
- Tests: `tests/graph_hidden.rs`, `tests/graph_session_hidden.rs`, `tests/hide_solo_window.rs`, `tests/hide_solo_history.rs` and the unit tests of `store/visible.rs` in gitmedussa-core.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
