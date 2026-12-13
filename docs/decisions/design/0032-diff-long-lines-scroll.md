# DES-0032: Long lines in the diff scroll sideways instead of wrapping

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL; the maintainer decides) |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

The approved diff mockup wraps a long line onto the next line. Iteration 2 built the diff view; the authors made choices where the mockup is silent or the build differed, and recorded each as a PROPOSAL for the maintainer to confirm. All are in use.

## Options considered

- Wrapping, as the mockup draws it.
- Horizontal scrolling, as built.

The record does not weigh them; it says how the second came about.

## Decision

Long lines in the diff: PROPOSAL: horizontal scrolling, where the mockup wraps lines. This came from an error in the main agent's brief and was kept on the reviewer's advice. The maintainer decides. Stays as it is for now, not changed in iteration 3 (2026-12-06).

## Consequences

A long line keeps its shape and the view scrolls sideways. The File view of the file history also scrolls both ways ([DES-0106](0106-blame-switches.md)).

## As built

In use in 0.5.1 ([`diff/scroll.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/scroll.rs)). The roadmap still lists it as a proposal for the maintainer. See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0033: The diff uses Menlo on macOS and Consolas on Windows, not JetBrains Mono](0033-diff-fonts-menlo-consolas.md)
- [DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Long lines in the diff". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
