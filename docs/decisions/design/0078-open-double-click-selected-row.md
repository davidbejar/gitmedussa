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

Built in iteration 6 (version 0.6.0), in `GraphView::press_row` (`crates/gitmedussa/src/graph/view.rs`). The first press on the selected row ends the selection (in the full graph it clears it, in the one-column graph it closes the diff first and keeps the row selected) and remembers the row in `ended_by_press`; a second press of the same double click on that row is ignored, so the selection ends once. A double click on any other row selects it. Tests: `tests/right_panel_collapse.rs` (`a_double_click_on_the_selected_row_clears_the_selection_once`, `a_double_click_on_a_row_leaves_it_selected`) and `tests/graph_multi_select.rs`.

## Related

- [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Right panel, collapsible", working choice (6). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
