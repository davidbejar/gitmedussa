# DES-0045: The left panel shows Local, Remote, Stashes and Tags with real counts, folders, a filter and a tick on the checked-out branch

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

The left panel lists a repository's branches, remotes, stashes and tags. In iteration 1 it was drawn from the mockup but its counts showed 0. Early GitKraken's panel had uppercase sections with count badges, branch folders from `/` in names (1.8.0), a filter across all sections (1.8.0) and a green check on the checked-out branch (1.7.0) ([research](../../research/early-gitkraken-features-and-design.md)). Decided in the interview of 2026-12-06.

## Options considered

The record names no alternatives.

## Decision

Left panel content: The whole left panel of the Main mockup: four sections (Local, Remote, Stashes, Tags) with real counts, sections that fold, a group row per remote, branch folders (names with `/`), the filter box, and a tick on the checked-out branch.

## Consequences

The panel's behaviour is set by the records that follow: click ([DES-0046](0046-left-panel-click.md)), filter ([DES-0047](0047-left-panel-filter.md)), order ([DES-0048](0048-left-panel-order.md)), folding ([DES-0049](0049-left-panel-folding.md)), the detached HEAD row ([DES-0050](0050-detached-head-row.md)) and ahead and behind counts ([DES-0051](0051-ahead-behind-counts.md)).

## As built

The panel is [`shell/left_panel/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/left_panel/view.rs), with its model in the core ([`panel/model.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/model.rs)). See [panels and layout](../../guide/panels-and-layout.md). Since fix round 0.5.1 the panel can be collapsed to a "Branches" strip ([DES-0122](0122-collapsible-side-panels.md)).

## Related

- [DES-0015: The main window mockup is approved as the look and feel](0015-main-window-mockup-approved.md)
- [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Left panel content". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
