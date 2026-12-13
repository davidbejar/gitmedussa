# DES-0058: A merge, rebase, cherry-pick or revert in progress shows a notice before the row text, and conflicted files are not marked

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Wording |
| Applies from | Iteration 3 |

## Context

A merge, rebase, cherry-pick or revert started outside gitMedussa can be in progress when a repository is shown. Early GitKraken showed a notice while an external rebase was in progress (2.6.0) ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

In-progress notice: During a merge, rebase, cherry-pick or revert, a notice such as "Merge in progress" stands in front of the row text. A notice only. Conflicted files are not marked; they are listed like any other changed file.

## Consequences

The user is told that an operation is half done; gitMedussa offers no way to continue or abort it in milestone 1.

## As built

The state is read from files in the Git folder; nothing is run ([`work_tree/operation.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/work_tree/operation.rs)). See [the commit graph](../../guide/graph.md).

## Related

- [DES-0057: The work-in-progress row reads "Uncommitted changes" with counts per kind](0057-wip-row-text.md)
- [DES-0062: Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch](0062-uncommitted-lists-details.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "In-progress notice". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
