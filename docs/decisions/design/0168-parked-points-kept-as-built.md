# DES-0168: The parked points of iteration 6 and fix round 0.6.1 that stay as built

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 7 (version 0.7.0) |

This record lists the parked points that the maintainer looked at and left as they are, so that they are not asked again.

## Context

Iteration 6 and fix round 0.6.1 left open points ([iteration 6](../../project/iterations/iteration-6.md#open-questions-and-assumptions-for-the-maintainer), [fix round 0.6.1](../../project/iterations/fix-round-0-6-1.md#assumptions-and-open-questions-for-the-maintainer)). On 2027-01-01 they were put to the maintainer in groups, with several choices allowed; a point left unselected stays as built.

## Options considered

For each point, to keep it as built or to change it. The other options offered in the question dialog are not recorded here.

## Decision

These stay as built:

- **Hide and solo:** a jump to a hidden commit made during a refresh is dropped.
- **Status bar count:** "Keep as built": no thousands separators, and "N of N" stays.
- **Selection:** "Keep all as built": Shift-click replaces the selection, Copy hash is off with several commits selected, a Cmd/Ctrl- or Shift-click during a refresh is dropped, and the behaviour of a triple click.
- **Row menu:** a row frozen during a refresh opens no menu.
- **Co-authors and hovers:** "Keep all as built", which was not the recommendation: the tooltip names 8 co-authors and the details panel 30, two co-authors are one person when the name or the email matches, the wide layout's author avatar has no tooltip, and an author also named as co-author is listed in both.
- **Small looks:** the tooltips of the "No branch" row, and the grey that blame uses both for a commit with no lane and for "Not committed yet".

Two faults were offered for 0.7.0 and not chosen; they stay known issues: the "Uncommitted changes" row shows no snake head in the narrow graph, and 1-point lines are not snapped to device pixels at Windows 125 % and 150 %.

Two technical points were not chosen either: a purpose field for the silent reads, and the benchmark's retry of a stalled launch and the order of its launches.

## Consequences

No work follows from these points in 0.7.0.

## As built

As in version 0.6.2.

## Related

- [DES-0156](0156-multi-selection-and-comparison.md), [DES-0153](0153-co-authors-in-tooltip-and-details.md), [DES-0157](0157-right-click-menu-on-a-commit-row.md), [DES-0158](0158-details-panel-commit-with-no-branch.md), [DES-0160](0160-status-bar-count-shown-of-total.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
