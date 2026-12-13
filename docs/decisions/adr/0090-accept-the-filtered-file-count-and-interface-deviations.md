# ADR-0090: Accept the count of filtered files that cannot be judged, and three interface details of iteration 3

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record accepts four results of iteration 3's earlier packages: the count of filtered files that cannot be judged, and three ways the interface differs from the mockup.

## Context

These are answers of the interview of 2026-12-08, under "Earlier packages". Item 30 follows from switching off filter drivers ([ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md)); items 33 to 35 are about the uncommitted-changes row, the left panel and the one-column graph beside a diff.

## Options considered

The record names no alternatives.

## Decision

- **30.** Filtered (Git LFS) files: a same-size change cannot be judged; it is counted and the count is
    shown. Accepted.

- **33.** Uncommitted row: its own free column, a solid ring, the four "not available" texts. Accepted.
- **34.** Left panel deviations from the mockup (uniform 28 px rows, chevrons, "gone" text, Escape in two
    steps). Accepted for now.
- **35.** One-column graph: the diff follows the selection; a renamed file is not followed. Accepted.

## Consequences

- The deviations from the mockup are recorded as accepted for now; the [design decisions](../../design/decisions.md) hold the interface rules.

## As built

See [The interface on GPUI](../../architecture/ui-gpui.md).

## Related

- [ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md).

Moved from the old decisions file: Decisions of 2026-12-08, items 30, 33, 34 and 35. The [source map](source-map.md) lists where every part of that file went.
