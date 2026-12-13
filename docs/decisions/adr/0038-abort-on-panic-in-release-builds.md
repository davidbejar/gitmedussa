# ADR-0038: Abort on panic in release builds

| | |
|---|---|
| Status | Open: in use, awaiting the maintainer |
| Date | 2026-12-03 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | Iteration 0 |

This record sets `panic = "abort"` in the release profile, so that a panic ends the application. It is in use and awaiting the maintainer's confirmation.

## Context

Rust can unwind the stack on a panic or abort the process. Unwinding needs tables and landing pads in the binary. The release profile was written in iteration 0 with speed first.

## Options considered

The record names no alternatives.

## Decision

From the old "Open" list:

> `panic = "abort"` in the release profile: in use, and a panic in our own background code ends the app.

## Consequences

- A smaller, faster binary; the comment in `Cargo.toml` says "No unwinding tables or landing pads: a smaller, faster binary. A panic ends the process."
- A panic on a background thread cannot be caught and recovered from: it ends the application. The roadmap carried this into iteration 1 as a known point.

## As built

[`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml), `[profile.release]`.

## Related

- [ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md).

Moved from the old decisions file: Open list, "`panic = \"abort\"`". The [source map](source-map.md) lists where every part of that file went.
