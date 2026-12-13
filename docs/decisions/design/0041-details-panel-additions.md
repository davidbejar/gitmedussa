# DES-0041: The details panel adds a Committer row, the UTC offset, line counts and notes for special changes

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL the maintainer confirms) |
| Area | Panels |
| Applies from | Iteration 2 |

## Context

The mockup's details panel shows the author and the date. Git records more: a committer who may differ from the author, a time zone, and changes that are not text (symlinks, submodules, mode and type changes).

## Options considered

The record names no alternatives.

## Decision

Added to the details panel: PROPOSAL: a Committer row when it differs from the author, the author's UTC offset in the long date, per-file line counts, notes for symlink, submodule, mode and type changes. "Stash" never shows, because stash refs are not loaded. No "Copied" feedback on the copy button.

## Consequences

The panel says more than the mockup where Git has more to say.

## As built

Two parts changed later. Stashes are loaded since iteration 3 and have their own details ([DES-0054: Selecting a stash shows its message, date, branch and one list of everything it holds](0054-stash-details.md)). The copy button now shows "✓ Copied" for 1.5 seconds ([`shell/copy_button.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/copy_button.rs)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0027: Commit details let you jump to a parent, copy the hash and see lines added and removed per file](0027-commit-details-extras.md)
- [DES-0054: Selecting a stash shows its message, date, branch and one list of everything it holds](0054-stash-details.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Added to the details panel". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
