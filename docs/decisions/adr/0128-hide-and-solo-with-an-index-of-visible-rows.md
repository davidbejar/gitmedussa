# ADR-0128: Hide and solo with an index of visible rows over the one table

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 6 (version 0.6.0) |

This record decides how the graph shows only some branches ([DES-0138](../design/0138-hide-and-solo-branches-in-milestone-1.md)).

## Context

The graph holds its rows in one table, which about twenty places use directly. Hiding or soloing a branch must show fewer commits.

## Options considered

- **An index of visible rows over the one table.** The table stays whole; the view reads through an index of the rows that are visible. The maintainer chose this. It is the largest rework, with about twenty direct uses of the table to change.
- **Reloading.** Reload the history with the hidden branches left out. This was the orchestrator's recommendation; the maintainer chose the other option over it. The source does not record the reasons for either side beyond that.

## Decision

An index of visible rows over the one table. The hide rule: a hidden branch's commits go only if no other visible branch, tag or HEAD reaches them. Solo just hides all the others (maintainer, 2026-12-15): it marks every other local and remote-tracking branch hidden, the hide rule applies unchanged, and tags, stashes and HEAD keep their commits visible; it has no state of its own, and a branch created later appears visible. The state is not saved across launches.

## Consequences

The largest rework of the iteration. Staffing: the index is written by Opus at high effort and reviewed by a second Opus. The benchmark records figures for hide, solo, "Show all" and the memory while branches are hidden; there is no new gate ([how an iteration runs](../../project/iteration-process.md#speed-gates-and-the-benchmark)).

## As built

Built in iteration 6 (version 0.6.0). The core keeps the hidden set (`HiddenRefs`, `crates/gitmedussa-core/src/store/visible.rs`) and the index of the rows shown over the one table of rows; the graph reads the rows through it (`graph/session.rs`, `graph/view/hiding.rs`, `GraphView::hide`, `unhide`, `hide_all`, `unhide_all`, `solo`, `show_all`). A commit stays when a shown branch, a tag, a stash or `HEAD` reaches it. Solo hides every other local and remote-tracking branch and keeps no state of its own. The set is kept across a refresh and a rebuild, a deleted branch drops out, a new load starts with nothing hidden, and nothing is saved across launches. The lanes are laid out again for the rows shown. Tests: `tests/graph_hidden.rs`, `tests/graph_session_hidden.rs` and the unit tests of `visible.rs`.

## Related

- [DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1](../design/0138-hide-and-solo-branches-in-milestone-1.md)
- [DES-0154: A jump to a hidden commit opens a dialog that gives the reason and asks "keep hidden" or "show all"](../design/0154-hidden-commit-dialog.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
