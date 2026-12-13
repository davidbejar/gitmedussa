# ADR-0106: Version the product: `0.<iteration>.0`, one source in `Cargo.toml`

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | 0.4.0 |

This record gives the product version numbers from iteration 4 on, following the maintainer's examples, with the version kept in one place.

## Context

Until iteration 4 the product had no version: iterations were named, not numbered. Releases start with 0.4.1 ([ADR-0107](0107-release-by-pushing-a-version-tag.md)).

## Options considered

The record names no alternatives.

## Decision

From "Decisions of 2026-12-11 (fix round after iteration 4): versions, tags and releases":

Decided by the maintainer on 2026-12-11. The round is version 0.4.1.

**Versions.**

- The product carries versions from now on. Iteration 4 is version 0.4.0 and its fix round is
  0.4.1. Milestone 1 will be version 1.0.0. Looking back, iteration 3 was 0.3.0 and its fix round
  0.3.1; nothing in the past is changed or re-tagged for them.
- The examples give a pattern, `0.<iteration>.0` for an iteration and `0.<iteration>.<n>` for its
  fix rounds, and `1.0.0` at milestone 1; the pattern is a reading of them, not a separate
  decision. Versions after 1.0.0 are not decided.
- The version lives in one place, the workspace version in `Cargo.toml`. The installers' file names
  follow it. The application shows it as "Version 0.4.1 (e7dfba7)": the version and the short
  commit of the build. Where the application shows it is in the
  [About card record, DES-0093](../design/0093-about-dialog.md).

Later answers: iteration 5 is version 0.5.0, "in the workspace `Cargo.toml` only" (2026-12-11):

**Version.** 0.5.0, in the workspace `Cargo.toml` only. It is released later, on the maintainer's
word; no subagent tags or releases anything in this iteration.

`CLAUDE.md` adds that iteration 5's fix round is 0.5.1 (decided 2026-12-12).

## Consequences

- Each iteration ends with a version ([How an iteration runs](../../project/iteration-process.md#how-an-iteration-runs), step 11).
- Versions after 1.0.0 are not decided.

## As built

The workspace version in [`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml); the About dialog in [`crates/gitmedussa/src/about.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/about.rs). See [Making a release](../../development/release.md).

## Related

- [ADR-0107](0107-release-by-pushing-a-version-tag.md).

Moved from the old decisions file: Decisions of 2026-12-11 (versions). Also stated in `CLAUDE.md`, Versions, which still holds it. The [source map](source-map.md) lists where every part of the old file went.
