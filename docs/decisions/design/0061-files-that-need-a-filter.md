# DES-0061: A file that needs a filter program is listed, and its diff says the diff is not available

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Diff |
| Applies from | Iteration 3 |

## Context

A repository's configuration can name a program, a clean filter, that Git runs on a file before comparing it; Git LFS works this way. gitMedussa's Git runs are built so that such programs do not run (architecture decisions; [threat model](../../security/threat-model.md)).

## Options considered

The record names no alternatives.

## Decision

Files that need a filter: A file that needs a program named by the repository's configuration (a clean filter, Git LFS for example) is still listed when Git can tell without the filter. Its diff area says the diff is not available because the file uses a filter.

Two points were left to check, in the row "To verify": TO VERIFY, settled by the first Opus package and reported: whether `git status` itself runs a repository's filters for some files; how older stashes are listed safely, since the safe command builder refuses `stash` and `reflog` today.

## Consequences

The file is listed, and the diff area says why there is no diff.

## As built

Both points to verify were settled by package 2 of iteration 3: `git status` does run filters for some files, and the safe runs prevent it; older stashes are listed with a safe `log -g` (roadmap, open points). The check is in the core ([`work_tree/attrs.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/work_tree/attrs.rs)). A file whose only change a clean filter hides has no row in the file history ([history uncommitted row note](../../design/notes/history-uncommitted-row.md)). How the application guards against repository programs is in the [threat model](../../security/threat-model.md).

## Related

- [DES-0008: Git Flow, submodules, Git LFS, Git hooks and profiles are not in the vision](0008-not-in-the-vision.md)
- [DES-0053: Each stash is its own row in the graph, attached to the commit it was made on](0053-stash-rows-in-graph.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", rows "Files that need a filter" and "To verify". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
