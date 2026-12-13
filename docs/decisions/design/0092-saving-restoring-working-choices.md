# DES-0092: What is saved, when it is written, and how a settings file is restored

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-11 |
| Decided by | Working choices of iteration 4's build (not asked, not decisions); the handling of an unreadable file is a decision of iteration 5 |
| Area | Tabs |
| Applies from | Iteration 4 (version 0.4.0); the unreadable-file rule from iteration 5 |

## Context

The maintainer decided what is saved between launches ([DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md)). The build had to decide the details: which keys, when the file is written, what happens with a file from a newer version or a damaged one.

## Options considered

The record names no alternatives.

## Decision

The working choices, sentence by sentence as recorded:

- What is saved of the view choices: the diff view's four choices, Path or Tree of each of the three right-panel contents (two new keys, `uncommitted.layout` and `stash.layout`, written only when `tree`), the graph's column widths, the two side panels' widths (cut to what a drag allows) and the left panel's folds per repository.
- Not saved: whether the right panel is open (it follows the selection).
- A folder on the command line is opened and shown in addition to the restored tabs (the tab that has it when there is one).
- The recent repositories are the repositories opened or shown, most recent first, ten at most, open tabs included; showing a tab moves it to the front; the file keeps the ones that are not open tabs, and a start puts the open tabs in front of them.
- A settings file written by a newer version is read as far as it is understood and never written over for the whole run (no notice is shown for it yet).
- A settings file that cannot be read is kept, not replaced (iteration 5, decision 11): one that was read but is not ours is moved aside inside the settings folder as `settings.txt.unreadable-<UTC time>`, the defaults are used, and a notice above the centre names the backup; one that could not be opened is left where it is and nothing is saved in that run, which the notice says.
- Working choices there: the cap of five backups with the oldest removed, the name and the notice's words.
- A file with a header and some damaged lines is not moved.
- Writes follow a change after a pause of 0.4 s (one write for a burst, at most one more after a write in flight), run on the background executor, and the last state is also written at the quit and when the window is closed.
- The column widths and the folds have no change event: they are written at the next tab event, change of window focus, change of a diff or Path/Tree choice, drag of a panel divider or the quit, so a crash right after changing one can lose it.
- A benchmark run reads and writes no settings.

## Consequences

Writing is batched and done off the main thread. A crash right after changing a column width or a fold could lose that change.

## As built

Fix round 0.5.1 changed one point: the graph's column widths now have a change event, so the sentence that the column widths "have no change event" no longer holds for them; it still holds for the folds ([graph column edges note](../../design/notes/graph-column-edges.md)). The divider sizes and the left panel's collapsed state are saved since 0.5.1 ([DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)). The code is in [`session/`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/session/saver.rs) and the core's [`settings/`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/store.rs). Every key is described in [the settings file](../../development/settings-file.md); see also [settings](../../guide/settings.md).

## Related

- [DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md)
- [DES-0088: View choices and column widths are saved once for the app, not per repository](0088-view-choices-saved-once.md)
- [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Saving and restoring working choices (not asked, not decisions)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
