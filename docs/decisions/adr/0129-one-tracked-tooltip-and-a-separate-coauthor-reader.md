# ADR-0129: One tracked tooltip drawn by the graph, and a separate small reader for co-authors

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 6 (version 0.6.0) |

This record decides how the hovers of the graph are drawn and how co-authors are read ([DES-0140](../design/0140-author-name-on-avatar-hover-in-milestone-1.md), [DES-0152](../design/0152-labels-hover-over-a-plus-chip.md), [DES-0153](../design/0153-co-authors-in-tooltip-and-details.md)).

## Context

The graph needs a tooltip over avatars and over the "+1" chip. Co-authors are named in the commit message; the maintainer decided that they are never loaded with the history.

## Options considered

The record names no alternatives.

## Decision

One tracked tooltip, drawn by the graph itself. The co-authors are read by a small, separate reader that starts on first use; the last 256 results are kept. Co-authors are read on hover for that one commit and never loaded with the history. Staffing: the reader is written by Opus at high effort and reviewed by a second Opus.

## Consequences

No extra work at load time and no extra reader until the first hover. The cache is bounded at 256 results.

## As built

Built in iteration 6 (version 0.6.0), package 6.

- **One tracked tooltip.** `GraphView` holds one `Hover` state (`graph/view/hover.rs`). One pair of mouse
  listeners (move, and the pointer leaving the window) is registered by the canvas that already measures
  the graph's view, with one hitbox; the row and the zone (avatar, "+N" chip, one-column node) are
  worked out from the pointer's position and the scroll offset (`graph/hover_zone.rs`), so no row element
  gets a handler and rows are not rebuilt for the tooltip. The tooltip is a deferred, anchored element at
  the pointer. The request for co-authors goes out when the tooltip shows, not for every row crossed.
- **A separate small reader.** `real_peek()` (`graph/wiring.rs`) makes the core `PeekReader` of a tab, with
  its LRU of 256, one per open repository tab; the scope that owns it ends it when the tab closes. Its
  opener does not start Git: it borrows the `Repository` the work-tree port has already opened
  (`WorkTreePort::opened_repository`, a non-opening accessor), so the reader runs on an already checked
  `Git` with the `Refresh` origin. If the repository is not open yet the answer is "absent" and the next
  hover asks again.
- **The status bar stays quiet.** The engine reports the stop of a `Refresh` read as "Git did not answer.
  Refresh stopped." with the command's name only. `GitSilence::apply` ignores that event for the reader's
  command, `git cat-file --batch` (`shell/git_prompt.rs`, `HOVER_READ_COMMAND`). The engine was not changed.
  Known loss: a stopped refresh read of the work tree's diff runs the same command and raises no note either;
  that read shows its own error. A change to the engine (a field naming the origin's purpose in the event)
  would remove the loss.
- Tests: the stand-in reader in `tests/peek_common/mod.rs`, `tests/graph_hover.rs`,
  `tests/graph_hover_narrow.rs`, `tests/details_co_authors.rs` (closing the tab ends the reader, the
  tooltip goes with a tab sent to the background) and `tests/hover_real.rs` (real `git`).

## Related

- [DES-0153: Co-authors are shown in the avatar's tooltip and in the details panel](../design/0153-co-authors-in-tooltip-and-details.md)
- [DES-0152: Hovering the "+1" chip of a label list shows all the labels, in both graphs](../design/0152-labels-hover-over-a-plus-chip.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
