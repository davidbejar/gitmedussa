# DES-0116: Open: should a change of a blame switch keep the old gutter until the new run is complete?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-12 |
| Decided by | Nobody yet; the maintainer decides |
| Area | History and blame |
| Applies from | Not decided |

## Context

The maintainer decided that blame results "are shown as they arrive" ([DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md)). When the user turns on "Detect moved lines" or "Detect copied lines", a new blame run starts. The package's author built: "A change of a switch clears the gutter and shows the new run's results as they arrive. The text does not move and the gutter keeps its width. Only one blame model is held at a time."

## The question

Open point for the maintainer (not decided): Whether a change of a switch should keep the old gutter until the new run is complete (above).

## Options considered: what each answer would change

The record states the alternative, for the maintainer to choose: "keep the old gutter on screen until the new run is complete, then swap. It never shows two results mixed and never flashes, but it stays frozen for as long as the run takes (13.7 s with \"Detect copied lines\" on the measured file), and if the new run is stopped or fails the old gutter stands beside switches that say otherwise. The first version of the package was built that way; the review changed it to the words of decision 7."

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md)

Source: the former design decisions file, section "The File view and the blame as built (iteration 5, package 6)", open point "Whether a change of a switch should keep the old gutter until the new run is complete". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
