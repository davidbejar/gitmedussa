# DES-0159: A long name in the Branch/tag column is cut in the middle

| Field | Value |
|---|---|
| Status | Amended by [DES-0165](0165-tooltip-on-a-cut-label.md) |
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

## Later decision (2027-01-01)

A cut label gets a tooltip with the whole name in version 0.7.0 ([DES-0165](0165-tooltip-on-a-cut-label.md)). It is not built.

## Consequences

The start of a name, such as "origin/", and its ending stay readable.

## As built

Built in fix round 0.6.1 (package P3, branch `it61/p3-graph-faults`). The code is `crates/gitmedussa/src/graph/cut.rs` (the rule, as plain logic), `LabelText::shown` in `graph/rowtext.rs` (the cache) and `labels_cell` and `chip` in `graph/view.rs`. The one-column graph's labels column uses the same cell, so it cuts the same way.

- **The width is an estimate, not a measurement.** No text is shaped. A chip has room for `floor((chip width - 18) / 6.4)` characters, the ellipsis included: the same 6.4 points per character and 18 points of padding and border that `label_width` uses to size a chip, so a name that `label_width` sizes whole is never cut. The chip width is the one the row already works out (at most 168 points, and the room that is left in the column for the last chip of a row).
- **The rule.** A name that fits is shown as it is. A longer one keeps its start and its ending around one "…", never more characters than the room (at least one, the "…" alone). When the name has a "/" and at least six characters of ending are left, the start is everything up to and including the first "/" ("origin/…hide-solo"); otherwise the room is split evenly, with the extra character at the end. It cuts between characters, so non-ASCII names are not broken. The "/" rule and the six characters are the builder's choice: the decision says only "start and ending".
- **Cost.** The shortened text is made once for each label and each number of characters of room, and kept in the label's row text (which the row text cache already keeps); a redraw at the same width hands the same text out again. A name that fits is the name itself, with no copy. While the column is dragged, a long name is cut again each time the room changes by a whole character (about every 6 points), once for each long label in view. The allocation test `a_redraw_of_labels_cut_in_the_middle_costs_no_more_than_one_of_labels_that_fit` holds the cost of a redraw (3,550 against 3,553 allocations), and no bound of `graph_alloc.rs` was raised. *Note of 2026-12-21: the reviewer of package P3 of fix round 0.6.1 reported 3,578 against 3,573 for the same test on the tree with all the round's merges; the figures above are those of the package branch. The scrolled-back redraw test has its own absolute cap, 3,706 with 3,712 as the bound; it is another test.*
- **Kept as before.** The label's full name is what the right-click menu, the "+N" chip's tooltip and its text line use. The chip still ellipsises at its end as a safety, so a name the estimate let through that is wider than its chip still shows an end ellipsis.
- **How good the estimate is, and the bold chip.** The reviewer measured it with the Mac's system font (GPUI's default, `.SystemUIFont`) at 11.5 points, the chip's type, on 25 realistic branch and tag names at chip widths from 60 to 168 points. Nothing was drawn on a screen; the text was measured with Apple's text API. In the medium weight of an ordinary chip the cut text takes 85 to 95 % of the room at the 168 point cap (131 to 146 of 154 points), and in at most one name of 25 at any width it was wider than the room, by up to 4 points. In the bold weight of the checked-out branch's chip the same estimate (6.4 points a character) was too narrow: up to 8 names of 25 overflowed by up to 8 points, which would show the middle cut and the end ellipsis together. So a bold chip, the checked-out branch's and `HEAD`'s, is sized and cut with 7.2 points a character (`CHAR_W_BOLD`, used by `label_width`); with it none of the 25 overflowed at any width. This makes the checked-out branch's chip a little wider than before (about 12 % of its text, at most the 168 point cap). Segoe UI on Windows was not measured.
- **Open.** The cut is by character, so a name with a combining mark or an emoji sequence at the cut can be split inside it; ref names with those are rare and nothing was done. A single label has no tooltip of its own (only the "+N" chip does, [DES-0152](0152-labels-hover-over-a-plus-chip.md)), so a cut name has no hover to show it whole.

## Related

- [DES-0152: Hovering the "+1" chip of a label list shows all the labels, in both graphs](0152-labels-hover-over-a-plus-chip.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's note of 2026-12-16 and his answer of 2026-12-21 in the question dialog, as the orchestrator relayed them.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
