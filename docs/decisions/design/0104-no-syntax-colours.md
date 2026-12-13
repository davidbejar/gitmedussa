# DES-0104: The file history has no syntax colours

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

The history mockup draws syntax colours: the as-built table of the File view lists them as a difference ([file view and blame note](../../design/notes/file-view-and-blame.md)). The roadmap keeps syntax colouring for a later milestone, to be checked against the memory budget.

## Options considered

The record names no alternatives.

## Decision

Syntax colours: None. They are not in milestone 1.

## Consequences

The File view's text is one colour. The diff view has none either.

## As built

No colouring is applied ([`history/file_view/body.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/file_view/body.rs)). Syntax colouring is an open point of the roadmap for a later milestone, to be measured against the memory budget first. See [limits](../../guide/limits.md).

## Related

- [DES-0105: The history screen's Diff view is the product's own diff view, with its saved choices](0105-history-diff-view.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Syntax colours". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
