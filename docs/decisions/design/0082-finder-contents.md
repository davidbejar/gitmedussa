# DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Search and finder |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

Early GitKraken had a Fuzzy Finder (Cmd/Ctrl+P, 1.1.0) and a separate Command Palette (Cmd/Ctrl+Shift+P, 1.4.0), merged into one surface in 2.6.0 ([research](../../research/early-gitkraken-features-and-design.md)). The approved finder mockup draws one box. The interview asked what it should list.

## Options considered

The record quotes the chosen option for files: "Also files, opening the diff". The other options are not recorded.

## Decision

Finder contents: One box offers: open and recent repositories; branches, tags and stashes, where Enter jumps to the item in the graph; changed files, where Enter opens that file's diff ("Also files, opening the diff"); and commands.

## Consequences

The finder does not list every tracked file, and does not open a file's history; iteration 5 kept it so ([DES-0099](0099-history-ways-in.md)).

## As built

The groups are BRANCHES, COMMANDS, FILES and REPOSITORIES (since 0.6.1 STASHES too, right after BRANCHES, holding the stashes that the mockup listed under BRANCHES; [`finder/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/finder/source.rs)). The details of each source are in [DES-0090](0090-finder-sources-package-13.md). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0083: The finder's commands are what the app can do, plus the mockup's write commands greyed out](0083-finder-commands.md)
- [DES-0084: The finder's files are those of the selection, and greyed-out commands rank lower](0084-finder-working-choices.md)
- [DES-0085: Cmd on the Mac and Ctrl on Windows, with P, Shift+P, F and 1 to 9, open the finder, its commands and the search, and switch tabs](0085-keys-finder-search-tabs.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Finder contents". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
