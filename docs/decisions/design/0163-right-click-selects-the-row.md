# DES-0163: A right-click on a commit row also selects the row

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 7 (version 0.7.0) |

This record changes what a right-click on a commit row does to the selection.

## Context

In 0.6.1 and 0.6.2 the right-click menu of a commit row does not change the selection ([DES-0157](0157-right-click-menu-on-a-commit-row.md)).

## Options considered

To keep the behaviour as built, or to change it. The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Right-click also selects the row". A row that is frozen during a refresh still opens no menu.

## Consequences

The menu and the selection refer to the same row.

## As built

Not built.

## Related

- Amends [DES-0157](0157-right-click-menu-on-a-commit-row.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
