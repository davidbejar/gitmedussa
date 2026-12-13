# DES-0117: Fix round 0.5.1 is version 0.5.1, released only on the maintainer's word

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer |
| Area | Project |
| Applies from | Fix round 0.5.1 |

## Context

Since 2026-12-11 the product carries versions: `0.<iteration>.0` for an iteration and `0.<iteration>.<n>` for its fix rounds. This is a decision about the project's process, recorded with the design decisions of the round because it was decided in the same question dialog.

## Options considered

The record names no alternatives.

## Decision

Version: This round is 0.5.1, in the workspace `Cargo.toml` only. It is released later, on the maintainer's word. No subagent tags or releases anything.

## Consequences

The version is shown in the About card as "Version 0.5.1" with the short commit ([DES-0093](0093-about-dialog.md)).

## As built

The version is the workspace version in [`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml) and is read by [`version.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/version.rs). How releases are made is in [release](../../development/release.md).

## Related

- [DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](0093-about-dialog.md)
- [DES-0069: Milestone 1 ends with one or more iterations of code review and documentation](0069-closing-milestone-1.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Version". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
