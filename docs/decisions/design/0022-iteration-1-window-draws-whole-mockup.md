# DES-0022: The iteration 1 window draws every part of the Main mockup, with unfinished parts disabled

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | Iteration 1 |

## Context

Iteration 1 built only the graph, but the approved main window ([DES-0015: The main window mockup is approved as the look and feel](0015-main-window-mockup-approved.md)) has tabs, a toolbar, two side panels and a status bar. The question was whether the first window shows only what works or the whole layout.

## Options considered

The record names no alternatives.

## Decision

Iteration 1 window: It draws every part of the Main mockup. A part that does not work yet is shown disabled.

## Consequences

The window has its final shape from the first iteration; later iterations bring parts to life rather than adding them. A disabled control shows what is coming without pretending to work.

## As built

Controls that change a repository are still drawn disabled in 0.5.1: the toolbar's write buttons and the greyed-out write commands of the finder ([DES-0083: The finder's commands are what the app can do, plus the mockup's write commands greyed out](0083-finder-commands.md)).

## Related

- [DES-0015: The main window mockup is approved as the look and feel](0015-main-window-mockup-approved.md)
- [DES-0023: Stage, Discard, hunk and line controls on a commit's diff are drawn disabled](0023-write-controls-drawn-disabled.md)

Source: the former design decisions file, section "Iteration 1: opening a repository", row "Iteration 1 window". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
