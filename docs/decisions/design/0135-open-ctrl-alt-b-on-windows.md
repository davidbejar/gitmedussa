# DES-0135: Open: where should Ctrl+Alt+B work on Windows?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Nobody yet; the maintainer decides |
| Area | Interaction |
| Applies from | Not decided |

## Context

The maintainer decided Ctrl+Alt+B toggles the right panel on Windows ([DES-0123](0123-panel-shortcuts.md)). Package 4 recorded: "On Windows Ctrl+Alt+B is bound outside text boxes only (`!TextInput`), because Ctrl+Alt is how AltGr arrives and AltGr+B types a character on some keyboards (Czech and Slovak); not tried on those keyboards."

## The question

As the roadmap words it (item 8): *On Windows, Ctrl+Alt+B is bound only outside text boxes (AltGr), and it still works while a right-click menu is open* (source: the package 4 re-review, a reading of the key contexts, not a test).

## Options considered: what each answer would change

From the roadmap: "Keep both, or bind it in text boxes too (AltGr+B types a character on some keyboards, for example Czech and Slovak), or make it do nothing while a menu is open."

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](0123-panel-shortcuts.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 4): the side panels, as built", "The keys"; and item 8 of the [roadmap's open points of fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
