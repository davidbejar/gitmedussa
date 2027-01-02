# DES-0162: Tags can be hidden and soloed, by the same rule and controls as branches

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 7 (version 0.7.0) |

This record lets tags be hidden and soloed. It reverses the decision of 2026-12-15 that only branches and remotes can be.

## Context

On 2026-12-15 the maintainer decided Hide and Solo for "Branches and remotes only: not tags and not stashes" ([DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)), and a tag keeps its commits shown. In 0.6.1 and 0.6.2 a right-click on a tag label opens the row's menu ([DES-0157](0157-right-click-menu-on-a-commit-row.md)).

## Options considered

To keep the behaviour as built, or to change it. The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Hide and Solo for tags" and, asked how, "Same rule and same controls as branches". The option covered, in the main agent's words: the eye in the left panel, the menus, the chips of the details panel, and "Show all" brings tags back.

On the row menu the maintainer added, in their own words: "We decided that hide and solo apply to tags, so right-click on a tag label has options". The tag label's menu offers Hide and Solo for the tag.

## Later decision (2027-01-01)

The maintainer chose "HEAD and stashes always show; tags follow Solo": soloing a branch hides the other branches and all tags as sources, and a tag's label still shows on a commit that stays visible. The rows that are never hidden are listed in [DES-0161](0161-hide-and-solo-also-hide-unreachable-commits.md#later-decision-2027-01-01).

## Consequences

A hidden tag no longer keeps its commits shown by itself. A tag label gets a menu of its own, where today a right-click on it opens the row's menu. Stashes are not part of this decision.

## As built

Only the rule is built so far, in iteration 7, in `crates/gitmedussa-core/src/store/visible.rs`: the core can hide, show and solo a tag. No menu, eye or chip offers it yet, and the counts speak of branches only. What a Solo of a branch does to the tags is in [DES-0161](0161-hide-and-solo-also-hide-unreachable-commits.md#as-built), and it already shows in the application.

- **A hidden tag** keeps no commits shown, and its label is not drawn, as for a hidden branch.
- **Solo of a tag** hides every branch and turns every other tag off; the commits of the tag, of `HEAD` and of the stashes stay.
- **A tag that a Solo turned off** can be shown by itself, and then keeps its commits again.
- **"Show all"** brings the tags back.
- A tag is known by its name: one that moves stays hidden, and one that is deleted is forgotten.

Two readings are the writer's. The maintainer has not answered them:

- **The label of a tag hidden by itself is not drawn**, by "same rule as branches", while the label of a tag that a Solo turned off is.
- **Solo of a tag in a repository with no branch hides nothing**, as a Solo of the only branch does: with no branch to hide, the other tags stay on.

## Related

- Amends [DES-0138](0138-hide-and-solo-branches-in-milestone-1.md) and [DES-0157](0157-right-click-menu-on-a-commit-row.md)
- [DES-0161](0161-hide-and-solo-also-hide-unreachable-commits.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
