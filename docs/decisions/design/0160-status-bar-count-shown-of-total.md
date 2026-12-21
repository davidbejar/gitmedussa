# DES-0160: While branches are hidden, the status bar counts shown commits of the total

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | Fix round 0.6.1 |

This record decides what the status bar's commit count says while branches are hidden. It is decided and built in 0.6.1 (see "As built").

## Context

In 0.6.0 the status bar's commit count includes the hidden commits ([Iteration 6, open questions](../../project/iterations/iteration-6.md)). The question was open in the outcome report of iteration 6, and the maintainer moved it into 0.6.1.

## Options considered

The question dialog of 2026-12-21 offered three ways to show the count:

- Shown of total, for example "1,240 of 100,000 commits".
- Visible commits only, "1,240 commits".
- Total plus hidden, "100,000 commits, 98,760 hidden".

The maintainer chose the first.

## Decision

While branches are hidden, the count reads "shown of total", for example "1,240 of 100,000 commits". With nothing hidden it stays as it is today.

## Consequences

The count says how much of the whole history is shown.

## As built

Built in fix round 0.6.1, package P5.

- While at least one branch is hidden the status bar reads "X of N commits loaded" (with the ellipsis while loading, "commit" when N is 1, "0 of N" when nothing is shown). With nothing hidden the text is exactly what it was. Numbers have no thousands separators, as before.
- X is `GraphView::shown_commit_count` and N is `GraphView::commit_count`, both with the stash rows left out (a stash row is never hidden, so it is always among the shown rows; `row_count` counts it, so it was not used for X). Both come from one pass over the stashes (`GraphView::commit_counts`), so hiding does not double the lookup the status bar already paid on each drain. X is the length of the index of shown rows: it does not walk the rows.
- The page keeps the shown count (`None` with nothing hidden) and rebuilds the text only when the loaded count, the shown count or the loading state changes. The window syncs it on each drain and on `VisibilityChanged`; the scroll path is not touched.
- "Something hidden" means the hidden set is not empty: hiding a branch whose commits another shown branch reaches gives "N of N commits loaded".
- Assumption: the wording keeps the "loaded" suffix and the plain number format (the dialog's example had neither). The alternative is "1,240 of 100,000 commits" with thousands separators.

## Related

- [DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1](0138-hide-and-solo-branches-in-milestone-1.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's answer of 2026-12-21 in the question dialog, as the orchestrator relayed it.
