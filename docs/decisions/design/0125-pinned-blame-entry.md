# DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer (decision 9b of the round); the push-out and the look are working choices |
| Area | History and blame |
| Applies from | Fix round 0.5.1 |

## Context

The blame gutter shows a commit's entry (author, age, short hash) only at the first line of each run of lines, as in the mockup. A long run whose first line is scrolled out of view showed no attribution on screen. Pinning it was one of the open points of iteration 5 ("Whether the gutter entry should stay pinned at the top of a long run"); the roadmap estimated it at about 20 lines.

## Options considered

Keep the entry at the first line only (as built in 0.5.0), or pin it. The record does not weigh them further.

## Decision

Open points taken: (b) In the blame gutter, the block's author, age and hash stay shown at the top when its first line is scrolled off.

## Consequences

The run that covers the top line shows its entry even when its first line is scrolled off.

## As built

The next run pushes the pinned entry up as it comes within one line of the top, like a sticky header. The pinned entry has the normal entry's tooltip and click, a 1 px line under it in the border colour, and blocks the mouse behind it except the wheel. See the [pinned entry note](../../design/notes/pinned-blame-entry-and-uncommitted-row.md), [`history/file_view/pin.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/file_view/pin.rs) and [file history and blame](../../guide/file-history-and-blame.md).

## Not seen on a screen

The pinned entry's look, with its 1 px line, was not seen on a screen.

## Related

- [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md)
- [DES-0130: Open: should the blame gutter's default width (216) grow?](0130-open-blame-gutter-default-width.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Open points taken", point (b). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
