# DES-0023: Stage, Discard, hunk and line controls on a commit's diff are drawn disabled

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

The approved diff mockup draws controls to stage and discard whole files, hunks and single lines, as early GitKraken had. Milestone 1 never writes to a repository, so these controls cannot work in iteration 2. Decided in the interview before iteration 2.

## Options considered

The record names no alternatives.

## Decision

Write controls on a commit's diff: Stage, Discard, hunk and line controls are drawn disabled.

## Consequences

The diff keeps the mockup's write controls, disabled. Some of the mockup's controls were left out rather than drawn disabled ([DES-0035](0035-no-stage-picked-trash-pill.md)).

## As built

The diff view is [`diff/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/view.rs). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0022: The iteration 1 window draws every part of the Main mockup, with unfinished parts disabled](0022-iteration-1-window-draws-whole-mockup.md)
- [DES-0035: The disabled diff controls leave out "Stage picked", the trash icon and the hunk header pill](0035-no-stage-picked-trash-pill.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "Write controls on a commit's diff". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
