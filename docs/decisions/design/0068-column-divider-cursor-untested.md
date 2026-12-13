# DES-0068: The column dividers' resize cursor has no test, under the standing exception

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Iteration 3 |

## Context

The project writes every behaviour test-first. On 2026-12-04 the maintainer approved a standing exception for code that the GPUI test platform cannot observe: pixel painting, window size and placement, the program entry point and quit behaviour. The mouse cursor shown over a column divider is one such thing. This is a decision about testing. The former design decisions file held it, so it is kept with the design records.

## Options considered

The record names no alternatives.

## Decision

Column divider cursor: The resize cursor on the column dividers stays untested, under the standing exception for what the test platform cannot observe.

## Consequences

Whether the cursor changes over a divider is checked by eye, not by a test.

## As built

The shared divider of fix round 0.5.1 shows the column resize cursor, and keeps it while dragging ([shared divider note](../../design/notes/shared-divider.md), [`shell/divider/handle.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/divider/handle.rs)).

## Related

- [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md)
- [DES-0066: The hash column never wraps and its default width fits seven characters of the real font](0066-hash-column-fits-seven.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Column divider cursor". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
