# DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

Git's blame can also detect lines moved within the file and lines copied from other files. Measured on the maintainer's Mac (M1 Pro) for a file of 13,462 lines with 2,815 commits, plain blame ended after 3.1 s, with moved lines 5.6 s, and with copied lines 13.7 s and about 600 MB in the Git process (architecture decisions, iteration 5 interview).

## Options considered

The record names no alternatives.

## Decision

Blame switches: Plain blame by default (git's default, the file followed across renames), plus two switches in the header beside "Show blame": "Detect moved lines" (within the file) and "Detect copied lines" (from other files). Both are off at every start and are not saved. Results are shown as they arrive.

## Consequences

The costly detection runs only when the user asks, each time.

## As built

The switches sit in a 34 px strip above the lines, not in the header, because in the test window they overlapped the Diff / File switch. With "Detect copied lines" on, "Detect moved lines" shows checked and cannot be changed (Git's rule). A change of a switch clears the gutter and shows the new run's results as they arrive. All of this is in the [file view and blame note](../../design/notes/file-view-and-blame.md); the strip's place and the gutter behaviour are open points ([DES-0113: Open: should the blame switches' strip stay above the lines, or go in the header?](0113-open-blame-strip-place.md), [DES-0116: Open: should a change of a blame switch keep the old gutter until the new run is complete?](0116-open-keep-old-gutter.md)). The code is in [`history/file_view/`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/file_view/controls.rs). See [file history and blame](../../guide/file-history-and-blame.md).

## Related

- [DES-0113: Open: should the blame switches' strip stay above the lines, or go in the header?](0113-open-blame-strip-place.md)
- [DES-0116: Open: should a change of a blame switch keep the old gutter until the new run is complete?](0116-open-keep-old-gutter.md)
- [DES-0118: "Show blame" works from the Diff side and switches to the File side with blame on](0118-show-blame-from-diff-side.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Blame switches". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
