# DES-0034: The hunk header has no function name and the hatch has 7 px stripes at 45 degrees

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL, for the maintainer to confirm) |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

Each part of a diff (a hunk) starts with a header such as `@@ -12,5 +12,7 @@`. In the split view, the side that has no line is filled with a hatch. The mockup draws both in detail; the build differs in four small ways.

## Options considered

The mockup's form (a function name after `@@`, a hatch of 5 px at 135 degrees, an SVG status marker) and the built form. The record gives no reasons.

## Decision

Hunk header and hatch: PROPOSAL: no function name after `@@`; the hunk header always prints `,1`; the hatch has 7 px stripes at 45 degrees (mockup: 5 px at 135); a glyph instead of the SVG status marker.

## Consequences

The hunk header and the hatch differ from the mockup in these four points.

## As built

In use in 0.5.1. The hatch and the rows are drawn in [`diff/body.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/body.rs). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0035: The disabled diff controls leave out "Stage picked", the trash icon and the hunk header pill](0035-no-stage-picked-trash-pill.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Hunk header and hatch". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
