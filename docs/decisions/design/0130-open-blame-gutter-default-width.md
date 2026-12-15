# DES-0130: Should the blame gutter's default width (216) grow?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-13) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | History and blame |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

The blame gutter is 216 points wide by default, its width until 0.5.0, and can be dragged between 140 and 400 since 0.5.1 ([DES-0120](0120-divider-limits.md)). In an entry the author name gives way first; the age is hidden below 207 pixels. The reviewer of a README screenshot after iteration 5 noticed author names cut in the gutter ("Ines Marqu...").

## The question

As the roadmap words it (item 3): *Should the blame gutter's default width (216) grow?* It still cuts author names.

## Options considered: what each answer would change

From the roadmap: "A wider default changes the saved-size default and the room left for the code in a narrow window."

## Decision

Yes: the default width of the blame gutter becomes 248 points. This amends the default in [DES-0120](0120-divider-limits.md); the limits of 140 and 400 stand.

## As built

Built in iteration 6 (version 0.6.0): the default width of the blame gutter is 248 points (`crates/gitmedussa/src/history/file_view/gutter.rs`); the limits of 140 and 400 are unchanged. Its tests are in the same file. The blame bands take the colour of the commit's lane in the graph (grey for a commit with no lane), see [DES-0115](0115-open-blame-colours-by-commit.md).

## Related

- [DES-0120: Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes](0120-divider-limits.md)
- [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](0125-pinned-blame-entry.md)

Source: item 3 of the [roadmap's open points of fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051) (related to the section "Fix round 0.5.1 (package 5): the dividers of the file history screen, as built"). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
