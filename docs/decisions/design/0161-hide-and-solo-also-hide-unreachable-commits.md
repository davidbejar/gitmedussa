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

The rule is built in iteration 7, in `crates/gitmedussa-core/src/store/visible.rs`.

- **While something is hidden**, a commit is shown when a ref that is not hidden, a stash or `HEAD` reaches it, and hidden otherwise. The checked-out branch counts as `HEAD` also when it is hidden: only its label goes. The history of `HEAD` and of each stash stays with them, so no line of the graph leads nowhere.
- **The "Uncommitted changes" row** is not part of the rule: the view draws it from the state of the work tree, whatever is hidden.
- **Solo of a branch** hides the other branches and turns the tags *off*: a tag that is off keeps no commits shown, and its label is still drawn where its commit stays. This is one flag, so a tag that a fetch brings later is off too, while a branch made later is shown, as before.

Choices made while building, which the maintainer has not answered:

- **With nothing hidden, every commit is shown**, as in 0.6.2, those that no ref reaches included.
- **The tags come back with the last hidden ref.** When the branches a Solo hid are shown again one by one, or deleted, the tags are on again with the last of them. Solo of the only branch of a repository therefore hides nothing. Otherwise commits would be missing while the count says that nothing is hidden and "Show all" is greyed out.

Three limits follow from what the load knows:

- A tag of a tag has no label in the graph and is not among its refs, so commits that only such a tag reaches are hidden while anything is.
- A stash that the load could not confirm as one is an ordinary commit that no ref reaches, and is hidden like one.
- While a load runs with something hidden, the row of a stash comes a moment after the commits around it: the loader says which rows are stashes right after the batch that holds them.

## Related

- Amends [DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)
- [DES-0162](0162-hide-and-solo-for-tags.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
