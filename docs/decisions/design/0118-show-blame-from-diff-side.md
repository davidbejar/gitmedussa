# DES-0118: "Show blame" works from the Diff side and switches to the File side with blame on

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Fix round 0.5.1 |

## Context

The "Show blame" box sits in the header of the history screen. The first build of iteration 5 followed the mockup and drew it dimmed on the Diff side, which looked like a dead control; the maintainer reported it on 2026-12-12.

## Options considered

The record names no alternatives.

## Decision

Show blame: "Show blame" works from the Diff side of the file history. One click on the box or on the label switches to the File side with blame on.

## Consequences

The box works on both sides of the screen.

## As built

On the Diff side it is drawn unchecked, whatever the state of blame, and a click shows the File side with blame on (the text is read, then blame starts as usual; the two switches stay off). On the File side it toggles blame as before. The box and the label are one hit area, as in the diff view's options ([file view and blame note](../../design/notes/file-view-and-blame.md), [`history/file_view/controls.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/file_view/controls.rs)). See [file history and blame](../../guide/file-history-and-blame.md).

## Related

- [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md)
- [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](0107-history-first-view.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Show blame". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
