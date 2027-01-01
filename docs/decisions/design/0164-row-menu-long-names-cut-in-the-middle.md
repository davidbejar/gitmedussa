# DES-0164: Long names in the row menu are cut in the middle

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 7 (version 0.7.0) |

This record notes the maintainer's choice about long branch names in the right-click menu of a commit row.

## Context

The menu is [DES-0157](0157-right-click-menu-on-a-commit-row.md). As built in 0.6.1, a branch name longer than 40 characters is cut in the middle by the rule of [DES-0159](0159-cut-long-labels-in-the-middle.md); the 40 characters were the builder's choice.

## Options considered

The other options offered in the question dialog are not recorded here.

## Decision

Among the points of the row menu, the maintainer chose "Long names cut in the middle".

## Consequences

The answer was taken down as a change to the row menu. How it differs from the cut already built (40 characters) is not recorded.

## As built

The middle cut at 40 characters of 0.6.1 is in the product (see [DES-0157](0157-right-click-menu-on-a-commit-row.md)). Nothing has been changed for 0.7.0.

## Related

- [DES-0157](0157-right-click-menu-on-a-commit-row.md)
- [DES-0159](0159-cut-long-labels-in-the-middle.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
