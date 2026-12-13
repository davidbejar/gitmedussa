# DES-0046: One click on a left-panel item jumps the graph to its commit

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

In early GitKraken a double-click on a branch checked it out ([research](../../research/early-gitkraken-features-and-design.md)). Milestone 1 does not check out. The record does not give further reasoning.

## Options considered

The record names no alternatives.

## Decision

Click: One click on an item scrolls the graph to its commit, selects it and shows its details. A click on a folder or a remote group folds or opens it. A double-click does nothing until checkout exists (milestone 2).

## Consequences

The left panel is a way to navigate the graph. The finder uses the same call for branches, tags and stashes ([DES-0090](0090-finder-sources-package-13.md)).

## As built

In [`shell/left_panel/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/left_panel/view.rs). See [panels and layout](../../guide/panels-and-layout.md).

## Related

- [DES-0045: The left panel shows Local, Remote, Stashes and Tags with real counts, folders, a filter and a tick on the checked-out branch](0045-left-panel-content.md)
- [DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands](0082-finder-contents.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Click". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
