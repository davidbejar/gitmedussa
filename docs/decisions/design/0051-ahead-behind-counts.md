# DES-0051: Ahead and behind counts are computed in the background for every tracking branch

| Field | Value |
|---|---|
| Status | Amended by an [architecture decision of 2026-12-10](../../architecture/decisions.md#decisions-of-2026-12-10-fix-round-after-iteration-3-ahead-and-behind) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

A local branch that tracks a remote branch can be ahead of it (commits not pushed) or behind it (commits not pulled). Counting takes time for hundreds of branches on a large history; the record sets a budget of 500 ms for 500 branches.

## Options considered

The record names a fallback, not an alternative: if the counts are too slow, count only the checked-out branch.

## Decision

Ahead and behind: Counts for every local branch that tracks a remote, computed in the background after the panel is drawn. If this takes more than 500 ms for 500 branches on the 100,000-commit data, only the checked-out branch gets counts, and the report says so.

## Consequences

The panel appears first; the counts fill in.

## As built

Replaced on 2026-12-10 by the maintainer's answers "Batches, parallel, cache", "3 second safety net" and "Retry on the next refresh": the counts are made in batches (the checked-out branch first, then the rows in view, then the rest), with up to four Git processes at once, and cached by the two commit ids; past a 3 s safety net only the checked-out branch is counted, and the next refresh tries again. The counting is in the core ([`panel/tracking.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/tracking.rs)). The full record is in the architecture decisions and the [roadmap](../../project/iterations/iteration-3.md). Since 0.5.1 the counts start only after a frame that draws the panel, so they wait while the panel is collapsed ([side panels note](../../design/notes/side-panels.md)).

## Related

- [DES-0045: The left panel is built whole: four sections with counts, folding, remote groups, branch folders, a filter and a tick](0045-left-panel-content.md)
- [DES-0004: gitMedussa stays lightning fast at about 100,000 commits and hundreds of branches](0004-performance-target.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Ahead and behind". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
