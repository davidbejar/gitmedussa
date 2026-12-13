# DES-0108: The File view uses the diff view's size limit, and blame starts after the text is shown and can be stopped

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

Blame on a long file with a long history is slow in Git itself (roadmap, iteration 5 risks). The record does not give further reasoning.

## Options considered

The record names no alternatives.

## Decision

Large files: The File view uses the diff view's size limit and its "Load anyway" notice, and the same refusal for binary files. Blame starts only after the file is shown and can be stopped. Closing the screen or selecting another commit stops the git run.

## Consequences

The text appears first, then the blame fills in.

## As built

Closing the screen, selecting another row, showing the Diff side, turning blame off and the Stop button each kill the `git` run (blame runs in the core, [`blame/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/blame/run.rs)). A line of more than 4,096 bytes shows its first 4,096 and a marker. See the [file view and blame note](../../design/notes/file-view-and-blame.md) and [file history and blame](../../guide/file-history-and-blame.md).

## Related

- [DES-0026: A very large diff is not loaded until the user chooses "Load anyway"](0026-large-diffs-load-anyway.md)
- [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Large files". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
