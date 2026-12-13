# ADR-0036: Use the macOS bundle identifier `io.github.davidbejar.gitmedussa`

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-03 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Release |
| Applies from | Iteration 0 |

This record uses `io.github.davidbejar.gitmedussa` as the macOS bundle identifier. It is a proposal in use, not yet confirmed.

## Context

A macOS application bundle carries a bundle identifier. This one was proposed with the macOS packaging of iteration 0 (package d); the packaging document marks it "PROPOSAL, not final". The reasoning for this identifier is not recorded.

## Options considered

The record names no alternatives.

## Decision

From the old "Open" list:

> The macOS bundle identifier `io.github.davidbejar.gitmedussa`: proposed and in use. (The minimum macOS is no longer part of this proposal: it is decided, see the next entry.)

The next entry is [ADR-0052](0052-require-macos-27.md).

## Consequences

The sources record no consequences beyond the decision's text.

## As built

[`packaging/macos/Info.plist.in`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/macos/Info.plist.in); see [Packaging: dmg and Windows installers](../../development/packaging.md).

## Related

- [ADR-0052](0052-require-macos-27.md).

Moved from the old decisions file: Open list, "The macOS bundle identifier". The [source map](source-map.md) lists where every part of that file went.
