# DES-0128: Should a details panel closed or opened by hand stay so across selection changes and restarts?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-13) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Panels |
| Applies from | Version 0.5.1 (as built; unchanged) |

## Context

The rule of 2026-12-10 ends a manual choice for the right panel at the next selection change ([DES-0076](0076-right-panel-collapsible.md)). Fix round 0.5.1 decided that collapsed states are saved ([DES-0121](0121-sizes-saved-one-set.md)). Package 4 kept the rule and saves nothing for the right panel: at a restart nothing is selected, so the panel is collapsed whatever was saved.

The package 4 note words it: **Open question for the maintainer** (not decided): should a details panel the user closed by hand stay closed (and one opened by hand stay open) across selection changes, and across restarts? Today's rule (2026-12-10) ends the manual choice at the next selection change, so nothing is saved for the right panel.

## The question

As the roadmap words it (item 1): *Should a details panel closed by hand stay closed, and one opened by hand stay open, across selection changes and restarts?* Today (rule of 2026-12-10) the manual choice ends at the next selection change, so the right panel's collapse is not saved, although decision 5 says collapsed states are saved.

## Options considered: what each answer would change

From the roadmap: "Yes: the right panel's collapse is saved and kept, and the automatic rule (open on a selection, close when nothing is selected) is given up or limited. No: the rule stays and the right panel's state is never saved."

## Decision

Keep today's rule: the manual choice ends at the next selection change, and nothing is saved for the right panel.

## As built

Holds as built in 0.5.1; nothing changes.

## Related

- [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)
- [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 4): the side panels, as built", the open question under "What is saved"; and item 1 of the [roadmap's open points of fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
