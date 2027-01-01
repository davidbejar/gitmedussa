# DES-0161: Hide and Solo also hide the commits that nothing shown reaches

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 7 (version 0.7.0) |

This record changes which commits stay in the graph while something is hidden.

## Context

[DES-0138](0138-hide-and-solo-branches-in-milestone-1.md) hides the commits of a hidden branch only if no other visible branch, tag or `HEAD` reaches them. In version 0.6.2 a commit that no ref reaches at all stays shown, because hiding did not remove it; this was a parked point of [iteration 6](../../project/iterations/iteration-6.md#open-questions-and-assumptions-for-the-maintainer). It was put to the maintainer with the other parked points on 2027-01-01.

## Options considered

To keep the behaviour as built, or to change it. The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Hide unreachable commits too": Hide and Solo also hide the commits that nothing shown reaches.

## Later decision (2027-01-01)

On what counts as reached, the maintainer chose "HEAD and stashes always show; tags follow Solo":

- The checked-out commit (also when `HEAD` is detached), the "Uncommitted changes" row and stash rows are never hidden.
- Soloing a branch hides the other branches and all tags as sources. A tag's label still shows on a commit that stays visible.

## Consequences

The graph can show fewer commits than 0.6.2 does with the same branches hidden. The status bar's count keeps its form ([DES-0168](0168-parked-points-kept-as-built.md)).

## As built

Not built. Version 0.6.2 shows a commit that no ref reaches (`crates/gitmedussa-core/src/store/visible.rs`).

## Related

- Amends [DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)
- [DES-0162](0162-hide-and-solo-for-tags.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
