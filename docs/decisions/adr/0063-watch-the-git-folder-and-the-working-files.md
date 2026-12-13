# ADR-0063: Watch both the `.git` folder and the working files, one refresh per burst

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record watches both the repository's `.git` folder and the working files, discards events from ignored folders without running Git, and groups a burst of events into one refresh.

## Context

Iteration 3 brought automatic refresh: the view follows changes made outside gitMedussa (a commit in a terminal, an edit in an editor). Changes to refs and the index happen in `.git`; uncommitted changes happen in the working files. Build folders such as `target` or `node_modules` change in bursts of thousands of files and are usually ignored by Git. The iteration 3 decisions were introduced like this:

Decided in the interview of 2026-12-06. Full text and work packages are in
[docs/roadmap.md](../../roadmap.md). Items marked PROPOSAL are the working choice until the maintainer
confirms them; items marked TO VERIFY are settled by a package and reported.

## Options considered

The record names no alternatives.

## Decision

From the iteration 3 table, row "What is watched":

> Both the `.git` folder and the working files. Events from ignored folders are discarded without running Git. A burst of events is grouped into one refresh.

## Consequences

- The watcher needs the list of ignored folders and must notice when it changes ([ADR-0084](0084-read-the-ignored-folder-list-when-ignore-rules-change.md)).
- The stack research had advised that watchers only mark state dirty and that a debounced refresh recomputes from Git, because both systems can drop events.

## As built

[`crates/gitmedussa-core/src/watch`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/watch) and [`crates/gitmedussa-core/src/refresh`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/refresh); see [The file watcher](../../architecture/watcher.md).

## Related

- [ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md) (how the watching is done), [ADR-0064](0064-refresh-automatically-only-while-the-window-can-be-seen.md), [ADR-0084](0084-read-the-ignored-folder-list-when-ignore-rules-change.md).

Moved from the old decisions file: Iteration 3 table, row "What is watched". The [source map](source-map.md) lists where every part of that file went.
