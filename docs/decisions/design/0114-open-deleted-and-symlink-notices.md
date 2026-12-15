# DES-0114: What should the File view show for a deleted file and for a symlink?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-12) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | History and blame |
| Applies from | Version 0.5.0 (as built; unchanged) |

## Context

The File view shows the file at the selected commit. The package's author chose: "A row that deleted the file says \"File deleted\" and reads nothing. A symlink shows a notice with its target and no lines or blame." The iteration 5 outcome lists this among the open points.

## The question

Open point for the maintainer (not decided): The notice for a Deleted row, and a symlink shown as a notice.

## Options considered: what each answer would change

- Keep the notices: a deleted file shows "File deleted" and no text; a symlink shows its target.
- The roadmap names one alternative for the deleted file: show the file as it was before. For the symlink the record names none.

## Decision

Keep both notices: "File deleted" for a row that deleted the file, and a notice with the target for a symlink.

## As built

Holds as built in 0.5.0; nothing changes.

## Related

- [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md)
- [DES-0108: The File view uses the diff view's size limit, and blame starts after the text is shown and can be stopped](0108-history-large-files.md)

Source: the former design decisions file, section "The File view and the blame as built (iteration 5, package 6)", open point "The notice for a Deleted row, and a symlink shown as a notice". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
