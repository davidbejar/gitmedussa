# DES-0025: A binary file shows its sizes and hashes, and MD5 is computed on a click

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

A binary file or an image has no lines to compare. Early GitKraken had an image-diff overlay ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives. An image preview was left out "yet".

## Decision

Binary files and images: A message with the old and new size and the Git hash of each side. MD5 is computed on a click ("Compute MD5"). No image preview yet.

## Consequences

Nothing large is read or hashed unless the user asks. The words of this and the other diff states were written by the package's author ([DES-0042](0042-diff-state-wording.md)).

## As built

Binary detection and the MD5 stream are in the core ([`diff/binary.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/binary.rs), [`diff/md5.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/md5.rs)). See [commit details and the diff](../../guide/commit-details-and-diff.md). On the uncommitted row of a file history the MD5 button answers "not available", as in the graph's diff of uncommitted files ([roadmap, iteration 5 open points](../../project/open-points.md)).

## Related

- [DES-0026: A very large diff is not loaded until the user chooses "Load anyway"](0026-large-diffs-load-anyway.md)
- [DES-0042: The diff's too-large, unchanged, missing, failed and MD5-failure states use wording the package's author wrote](0042-diff-state-wording.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "Binary files and images". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
