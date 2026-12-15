# DES-0113: Should the blame switches' strip stay above the lines, or go in the header?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-12) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | History and blame |
| Applies from | Version 0.5.0 (as built; unchanged) |

## Context

The maintainer decided that the two blame switches sit "in the header beside \"Show blame\"" ([DES-0106](0106-blame-switches.md)). The package's author put "Detect moved lines", "Detect copied lines", the progress sign and "Stop" in a strip of 34 px above the lines, shown while blame is on, because the switches do not fit beside the Diff / File switch in the centre column: in the test window they overlapped it. The iteration 5 outcome, written on 2026-12-12, lists this among the open points.

## The question

Open point for the maintainer (not decided): The strip's place (above the lines, instead of in the header).

## Options considered: what each answer would change

- Keep the strip above the lines: the switches, the progress sign and "Stop" stay in a 34 px strip shown only while blame is on.
- Put the switches in the header, as decided: the record says they overlapped the Diff / File switch in the test window, so the header would need another layout.

## Decision

Keep the blame strip above the lines, where the package's author put it. The switches do not move into the header. This amends the place named in [DES-0106](0106-blame-switches.md) ("in the header beside Show blame").

## As built

Holds as built in 0.5.1; nothing changes.

## Related

- [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md)

Source: the former design decisions file, section "The File view and the blame as built (iteration 5, package 6)", open point "The strip's place". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
