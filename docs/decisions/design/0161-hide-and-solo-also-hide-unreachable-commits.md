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

- **While something is hidden**, a commit is shown when a ref that is not hidden, a stash or `HEAD` reaches it, and hidden otherwise. The checked-out branch counts as `HEAD` also when it is hidden: only its label goes.
- **The "Uncommitted changes" row** is not part of the rule: the view draws it from the state of the work tree, whatever is hidden.
- **Solo of a branch** hides the other branches and turns the tags *off*: a tag that is off keeps no commits shown, and its label is still drawn where its commit stays.

One choice is the main agent's, made for the work package as the conservative one. The maintainer has not answered it:

- **With nothing hidden, every commit is shown**, as in 0.6.2, those that no ref reaches included.

These are the writer's readings of the decision. The maintainer has not answered them either:

- **The history of `HEAD` and of each stash stays with them.** The maintainer's words name the checked-out commit and the stash rows only. Without their history their lines in the graph would lead nowhere.
- **A tag that comes after the Solo is off too**, as after a fetch. A branch that comes after it is shown, as before.
- **The tags stay off while any branch or tag is hidden.** Showing some of the branches that the Solo hid does not bring the tags back.
- **The tags come back with the last hidden ref.** When the branches a Solo hid are shown again one by one, or deleted, the tags are on again with the last of them. Otherwise commits would be missing while the count says that nothing is hidden and "Show all" is greyed out.
- **Solo of the only branch of a repository hides nothing**, for the same reason: the commits that only tags or nothing reach stay.

Limits that follow from what the load knows, all of them only while something is hidden:

- A tag of a tag that Git does not resolve to a commit has no label in the graph and is not among its refs, so commits that only such a tag reaches are hidden. The same holds for a remote's own `HEAD` (`refs/remotes/<remote>/HEAD`) when it points at a commit that no branch of the graph reaches.
- A stash that the load could not confirm as one is an ordinary commit in the graph. It is hidden when nothing shown reaches it, although the decision says that stash rows are never hidden.
- While a load runs, the row of a stash comes a moment after the commits around it: the loader says which rows are stashes right after the batch that holds them. Each time it does, the rows shown and their lanes are worked out again.

One text of the application is no longer always true: the dialog on a jump to a hidden commit ([DES-0154](0154-hidden-commit-dialog.md)) says "Only branches you have hidden lead to it", also for a commit that only a tag or nothing leads to. Its "Show all" does bring the commit back. The text is not changed here.

## Related

- Amends [DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)
- [DES-0162](0162-hide-and-solo-for-tags.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
