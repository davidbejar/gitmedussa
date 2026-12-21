# DES-0159: A long name in the Branch/tag column is cut in the middle

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Fix round 0.6.1 |

This record decides how a branch or tag name that does not fit is shortened. It is decided and built in fix round 0.6.1 (see "As built").

## Context

A long name in the Branch/tag column is cut at the end today, for example "origin/it…", so the part that tells branches apart is lost. On 2026-12-16 the maintainer noted: "keeping the ending is probably better".

## Options considered

The question dialog of 2026-12-21 offered two ways to shorten a long name:

- Cut in the middle, so that the start and the ending both stay readable.
- Cut at the start, keeping the ending: "…selection-hide-solo".

The maintainer chose the first.

## Decision

A long name is cut in the middle, so that the start and the ending both stay readable, for example "origin/…hide-solo".

## Consequences

The start of a name, such as "origin/", and its ending stay readable.

## As built

Built in fix round 0.6.1 (package P3, branch `it61/p3-graph-faults`). The code is `crates/gitmedussa/src/graph/cut.rs` (the rule, as plain logic), `LabelText::shown` in `graph/rowtext.rs` (the cache) and `labels_cell` and `chip` in `graph/view.rs`. The one-column graph's labels column uses the same cell, so it cuts the same way.

- **The width is an estimate, not a measurement.** No text is shaped. A chip has room for `floor((chip width - 18) / 6.4)` characters, the ellipsis included: the same 6.4 points per character and 18 points of padding and border that `label_width` uses to size a chip, so a name that `label_width` sizes whole is never cut. The chip width is the one the row already works out (at most 168 points, and the room that is left in the column for the last chip of a row).
- **The rule.** A name that fits is shown as it is. A longer one keeps its start and its ending around one "…", never more characters than the room (at least one, the "…" alone). When the name has a "/" and at least six characters of ending are left, the start is everything up to and including the first "/" ("origin/…hide-solo"); otherwise the room is split evenly, with the extra character at the end. It cuts between characters, so non-ASCII names are not broken. The "/" rule and the six characters are the builder's choice: the decision says only "start and ending".
- **Cost.** The shortened text is made once for each label and each number of characters of room, and kept in the label's row text (which the row text cache already keeps); a redraw at the same width hands the same text out again. A name that fits is the name itself, with no copy. While the column is dragged, a long name is cut again each time the room changes by a whole character (about every 6 points), once for each long label in view. The allocation test `a_redraw_of_labels_cut_in_the_middle_costs_no_more_than_one_of_labels_that_fit` holds the cost of a redraw (3,550 against 3,553 allocations), and no bound of `graph_alloc.rs` was raised.
- **Kept as before.** The label's full name is what the right-click menu, the "+N" chip's tooltip and its text line use. The chip still ellipsises at its end as a safety, so a name the estimate let through that is wider than its chip still shows an end ellipsis.
- **How good the estimate is.** The reviewer measured it with the Mac's own Helvetica at 11.5 points (the chip's font; nothing was drawn on a screen) on ten realistic branch names, at chip widths of 84, 100, 120 and 168 points, regular and bold. The cut text took about 75 to 90 % of the room at the 168 point cap (118 to 140 of 154 points, bold included), so the estimate cuts three or four characters earlier than it needs to, and none of the ten overflowed at the other widths. It is too narrow only for names with many wide capitals (a name of "M" and "W" overflowed by 2 points regular and 9 bold); only then does the chip show the cut and the end ellipsis together. Segoe UI on Windows was not measured. The estimate was therefore left as it is, and not made narrower for bold chips.
- **Open.** The cut is by character, so a name with a combining mark or an emoji sequence at the cut can be split inside it; ref names with those are rare and nothing was done. A single label has no tooltip of its own (only the "+N" chip does, [DES-0152](0152-labels-hover-over-a-plus-chip.md)), so a cut name has no hover to show it whole.

## Related

- [DES-0152: Hovering the "+1" chip of a label list shows all the labels, in both graphs](0152-labels-hover-over-a-plus-chip.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's note of 2026-12-16 and his answer of 2026-12-21 in the question dialog, as the orchestrator relayed them.
