# DES-0038: Words inside strings and comments get their own word marks

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL, for the maintainer to confirm) |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

Word diff marks the words that changed inside a changed line. The mockup treats a whole string or a whole comment as one token, so a one-word change inside a string marks the whole string.

## Options considered

The mockup's rule (each string or comment is one token) and the built rule. The record gives no reason.

## Decision

Word marks: PROPOSAL: words inside strings and comments are marked (the mockup treats each as one token).

## Consequences

A changed word in a comment or a message string is marked alone.

## As built

In use in 0.5.1. Lines are paired by similarity, and very long lines and blocks get no word marks; the limits are in the architecture decisions. The marks are computed in the core ([`diff/words.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/words.rs), [`diff/tokens.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/tokens.rs)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras](0007-later-era-extras.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Word marks". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
