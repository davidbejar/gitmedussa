# DES-0101: A "Show N later commits" line adds the file's later commits on the checked-out branch

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

The history starts at the commit the user came from ([DES-0100](0100-history-start-point.md)). The file may have changed after it, on the way to the checked-out commit.

## Options considered

The record names no alternatives.

## Decision

"Show N later commits": When the file has later commits between the commit the user came from and the checked-out commit (HEAD), a line "Show N later commits" appears at the top of the list. A click adds them above, newest first, and the commit the user came from stays selected. If that commit is not part of the checked-out branch, no line appears.

## Consequences

The user starts where they were and can see what came after.

## As built

The runs are in [`history/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/source.rs). No line appears when `HEAD` is the start, when `HEAD` names no commit, or when the later run fails; it is not offered before the earlier run has delivered a row or ended ([file history screen note](../../design/notes/file-history-screen.md)). See [file history and blame](../../guide/file-history-and-blame.md).

## Not seen on a screen

The roadmap lists "Show N later commits" as still unseen by anyone after iteration 5.

## Related

- [DES-0100: A file's history starts at the commit the user came from and goes back in time, following renames](0100-history-start-point.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "\"Show N later commits\"". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
