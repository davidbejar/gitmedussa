# DES-0078: Should a double click on the selected row leave it selected?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-10) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Interaction |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

A click on the selected row clears the selection, and the right panel collapses ([DES-0076](0076-right-panel-collapsible.md)).

## The question

The build's working choice (6): "only the first press of a click clears the selected row, so a double click leaves it selected; found in review, to be put to the maintainer: a double click on the selected row clears it on the first press and selects it again on the second, so the panel collapses and opens again and the commit's details are requested once more".

## Options considered: what each answer would change

The record names no alternative rule. As built, a double click on the selected row makes the panel collapse and open again and asks for the commit's details once more.

## Decision

A double click on the selected row clears the selection once: the second press is ignored.

## As built

Not changed yet. The two readings in the record's text differ about what the second press does today; whether 0.5.1 already ignores it was not checked when this decision was recorded, and iteration 6 builds or confirms the rule.

## Related

- [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Right panel, collapsible", working choice (6). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
