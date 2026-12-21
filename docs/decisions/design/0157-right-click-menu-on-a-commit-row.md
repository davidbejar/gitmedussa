# DES-0157: A right-click on a commit row opens a menu with Hide and Solo for its branches

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Fix round 0.6.1 |

This record decides the right-click menu of a commit row: what it offers on a row with one branch, with several branches and with none. It is decided and not yet built.

## Context

Hide and Solo of a branch ([DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)) are offered on a branch's label chip and in the branches panel. On 2026-12-16, trying 0.6.0, the maintainer right-clicked commit nodes looking for Hide and Solo and found none. The problem is discoverability. He said: "ok, put this then into 0.6.1 fixes round" ([ADR-0130](../adr/0130-fix-round-0-6-1-and-its-scope.md)).

## Options considered

For a row with several branches the question dialog of 2026-12-21 offered three shapes:

- A flat list: one "Hide" line and one "Solo" line per branch.
- A submenu per branch, with Hide and Solo inside it.
- A flat list with submenus past three branches.

The maintainer typed his own answer: like the third, but with four branches still flat, and submenus for five or more.

## Decision

A right-click on a commit row (a graph node) opens a menu with Hide and Solo for the branches at that commit.

- **One branch or up to four:** a flat list, with one `Hide <branch>` line and one `Solo <branch>` line for each branch.
- **Five branches or more:** one line for each branch, which opens a submenu with Hide and Solo.
- Then "Show all".
- **A row with no branch** (decided 2026-12-16, the question dialog's "Disabled items + note"): the menu still opens, with the same shape. Hide and Solo are greyed out, a line says "This commit has no branch", and "Show all" is active only when something is hidden.

## Consequences

The same actions can be reached from the row, the label chip and the branches panel. With up to four branches the menu holds at most eight lines of Hide and Solo, and from five branches on it holds one line per branch.

## As built

Not built. Fix round 0.6.1 has not started.

## Related

- [DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1](0138-hide-and-solo-branches-in-milestone-1.md)
- [DES-0158: The details panel shows a dimmed eye and viewfinder for a commit with no branch](0158-details-panel-commit-with-no-branch.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's words and answers of 2026-12-16 and 2026-12-21, as the orchestrator relayed them.
