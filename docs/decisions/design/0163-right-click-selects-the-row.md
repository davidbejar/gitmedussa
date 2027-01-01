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

## Later decision (2027-01-01)

On the special cases, the maintainer chose "Standard rule everywhere":

- A right-click on a row inside a multi-selection keeps the selection. On a row outside it, the selection becomes that one row.
- The same holds on a branch or tag label, on the "Uncommitted changes" row and on stash rows.
- Rows frozen during a refresh still open no menu, and a right-click on them does not change the selection.

## Consequences

The menu and the selection refer to the same row.

## As built

Not built.

## Related

- Amends [DES-0157](0157-right-click-menu-on-a-commit-row.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
