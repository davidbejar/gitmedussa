# DES-0115: Should blame colours follow the commit id, or the graph lane or the run as in the mockup?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-12) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | History and blame |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

In the blame gutter each run of lines from one commit has a colour band and one of two backgrounds. The mockup alternates the background by the run's number and takes the band colour from the lane. The package's author chose both by the commit's id, "not by the run's number or the graph lane. A commit then has the same colours while results arrive and in every file. Two neighbouring commits can share a colour, so a 1 px line in the border colour marks the first line of every run except line 1." The reason given: "The run's number changes while results arrive, which would make colours flicker".

## The question

Open point for the maintainer (not decided): Colours chosen by commit id rather than by lane or run.

## Options considered: what each answer would change

- By commit id (as built): steady colours while results stream in and across files; neighbouring runs can share a colour, so a 1 px line marks each run.
- By the run's number and the lane, as in the mockup: colours would match the graph's lanes, and would change while results arrive.

## Decision

The colour of a blame band comes from the graph lane of the commit; the background comes from the commit id. A commit with no lane gets a grey band. The band colours follow the graph: they are recoloured when the graph changes or when something is hidden.

## As built

Not built yet. In 0.5.1 both band and background come from the commit id.

## Related

- [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md)

Source: the former design decisions file, section "The File view and the blame as built (iteration 5, package 6)", open point "Colours chosen by commit id rather than by lane or run". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
