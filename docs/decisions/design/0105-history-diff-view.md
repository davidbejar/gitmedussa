# DES-0105: The history screen's Diff view is the product's own diff view, with its saved choices

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

The history screen shows, on its Diff side, what each commit changed in the file.

## Options considered

The record names no alternatives.

## Decision

Diff view of the history screen: The product's existing diff view, with its option bar and the app's saved diff choices.

## Consequences

The diff looks and behaves the same everywhere: modes, word diff, ignore whitespace, the size limit and "Load anyway".

## As built

The diff side is [`history/diff_pane.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/diff_pane.rs). The screen stacks two headers on the right side: a strip that names the commit, and the diff view's own file header ([file history screen note](../../design/notes/file-history-screen.md)). See [file history and blame](../../guide/file-history-and-blame.md).

## Related

- [DES-0026: A very large diff is not loaded until the user chooses "Load anyway"](0026-large-diffs-load-anyway.md)
- [DES-0104: The file history has no syntax colours](0104-no-syntax-colours.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Diff view of the history screen". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
