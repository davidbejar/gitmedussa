# DES-0130: Open: should the blame gutter's default width (216) grow?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Nobody yet; the maintainer decides |
| Area | History and blame |
| Applies from | Not decided |

## Context

The blame gutter is 216 points wide by default, its width until 0.5.0, and can be dragged between 140 and 400 since 0.5.1 ([DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](0120-divider-limits.md)). In an entry the author name gives way first; the age is hidden below 207 pixels. The reviewer of a README screenshot after iteration 5 noticed author names cut in the gutter ("Ines Marqu...").

## The question

As the roadmap words it (item 3): *Should the blame gutter's default width (216) grow?* It still cuts author names.

## Options considered: what each answer would change

From the roadmap: "A wider default changes the saved-size default and the room left for the code in a narrow window."

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](0120-divider-limits.md)
- [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](0125-pinned-blame-entry.md)

Source: item 3 of the roadmap's open points of fix round 0.5.1 (related to the section "Fix round 0.5.1 (package 5): the dividers of the file history screen, as built"). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
