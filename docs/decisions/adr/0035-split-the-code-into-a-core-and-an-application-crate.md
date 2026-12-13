# ADR-0035: Split the code into a core crate and an application crate

| | |
|---|---|
| Status | Open: proposal in use, awaiting the maintainer |
| Date | 2026-12-03 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | Iteration 0 |

This record splits the Cargo workspace into a core library with no UI dependency, `gitmedussa-core`, and the application, `gitmedussa`. It is a proposal in use, not yet confirmed.

## Context

The core (Git engine, loader, layout, watcher, settings) must be testable without a window, and the toolkit choice should stay separable from the data. The stack research had suggested "designing the core behind a coarse, pull-based boundary (the UI asks for row ranges and gets plain data)". The crate layout was proposed in iteration 0's skeleton package and shown in the iteration's explanation.

## Options considered

The record names no alternatives.

## Decision

From the old "Open" list, waiting for the maintainer's confirmation:

> The crate layout (`gitmedussa-core`, `gitmedussa`): proposed and in use.

## Consequences

- The core's tests run without GPUI.
- A third crate, `gitmedussa-testrepo`, generates the test repositories and is not shipped.

## As built

[`crates/README.md`](https://github.com/davidbejar/gitmedussa/blob/main/crates/README.md) describes each crate; see [Crates](../../architecture/crates.md).

## Related

- [ADR-0013](0013-write-the-core-in-rust.md), [ADR-0022](0022-use-gpui-for-the-interface.md).

Moved from the old decisions file: Open list, "The crate layout". The [source map](source-map.md) lists where every part of that file went.
