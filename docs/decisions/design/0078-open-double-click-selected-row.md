# DES-0078: Open: a double click on the selected row clears and selects it again

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-10 |
| Decided by | Nobody yet; found in review, to be put to the maintainer |
| Area | Interaction |
| Applies from | Not decided |

## Context

A click on the selected row clears the selection, and the right panel collapses ([DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)).

## The question

The build's working choice (6): "only the first press of a click clears the selected row, so a double click leaves it selected; found in review, to be put to the maintainer: a double click on the selected row clears it on the first press and selects it again on the second, so the panel collapses and opens again and the commit's details are requested once more".

## Options considered: what each answer would change

The record names no alternatives. As built, a double click on the selected row makes the panel collapse and open again and asks for the commit's details once more. A different rule would avoid that flicker and the repeated request; the record does not propose one.

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Right panel, collapsible", working choice (6). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
