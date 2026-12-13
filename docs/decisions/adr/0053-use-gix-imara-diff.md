# ADR-0053: Use `gix-imara-diff` 0.3.4 for the line diff

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Technology |
| Applies from | Iteration 2 |

This record uses `gix-imara-diff` 0.3.4, gitoxide's maintained copy of `imara-diff`, for the line diff, with three more crates. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

The diff engine decision named `imara-diff` ([ADR-0044](0044-compute-line-diffs-in-rust.md)). While building iteration 2 the package found that `imara-diff` 0.2.0 takes quadratic time on repeated lines. The iteration 2 choices (this record and [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md) to [ADR-0062](0062-use-the-native-menu-bar-on-macos-only.md)) were introduced like this:

Built in iteration 2 and awaiting the maintainer's confirmation. Figures were measured on the
maintainer's Mac unless said otherwise. Windows was not measured. The outcome and the open points
are in the [iteration 2 page](../../project/iterations/iteration-2.md).

## Options considered

- **`gix-imara-diff` 0.3.4** (taken).
- **`imara-diff` 0.2.0**, the library named in [ADR-0044](0044-compute-line-diffs-in-rust.md). Against: quadratic time on repeated lines.

## Decision

The old "Open" list pointed to all of them:

> PROPOSALS of iteration 2, all in use: see "PROPOSAL, in use: iteration 2 diff and details choices" below.

That table had the columns "Topic", "Choice taken" and "Alternative". Its row "Diff library and crates":

> `gix-imara-diff` 0.3.4 (gitoxide's maintained copy of `imara-diff`), because `imara-diff` 0.2.0 takes quadratic time on repeated lines. Also `md-5` 0.10.6, `embed-resource` 3 at build time for the Windows icon, and `bstr`.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- `md-5` serves the on-request MD5 ([ADR-0049](0049-compute-a-binary-files-md5-only-on-request.md)); `embed-resource` puts the icon into the Windows executable.

## As built

[`crates/gitmedussa-core/Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/Cargo.toml) and [`crates/gitmedussa/build.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/build.rs); see [The diff engine](../../architecture/diff.md).

## Related

- Concerns [ADR-0044](0044-compute-line-diffs-in-rust.md): it is built with another library than the one that decision named. This is a working choice awaiting the maintainer, so it does not amend that decision. The outcome and the open points of iteration 2 are in [Iteration 2](../../project/iterations/iteration-2.md).

Moved from the old decisions file: PROPOSAL, in use: iteration 2 diff and details choices, row "Diff library and crates". The [source map](source-map.md) lists where every part of that file went.
