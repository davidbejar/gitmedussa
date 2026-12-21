# DES-0158: The details panel shows a dimmed eye and viewfinder for a commit with no branch

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-16 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Fix round 0.6.1 |

This record decides what the details panel shows in place of the branch chips when the selected commit has no branch. It is decided and not yet built.

## Context

In the details panel the label chips carry the eye and the viewfinder (Hide and Solo) of a branch ([DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)). A commit that no branch reaches has no chip, so the two icons would not be there. This came up on 2026-12-16 together with the row menu of [DES-0157](0157-right-click-menu-on-a-commit-row.md).

## Options considered

The question dialog offered options; the record holds only the one chosen, "Disabled icons + tooltip".

## Decision

For a commit with no branch, a dimmed eye and a dimmed viewfinder stay where the label chips normally are. Their tooltip says "This commit has no branch".

## Consequences

The panel keeps the same shape for every commit, and the user sees why Hide and Solo are not available.

## As built

Not built. Fix round 0.6.1 has not started.

## Related

- [DES-0157: A right-click on a commit row opens a menu with Hide and Solo for its branches](0157-right-click-menu-on-a-commit-row.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's answer of 2026-12-16 in the question dialog, as the orchestrator relayed it.
