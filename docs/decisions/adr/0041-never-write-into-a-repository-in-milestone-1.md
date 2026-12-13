# ADR-0041: Never write into a repository in milestone 1

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 1 |

This record keeps milestone 1 strictly read-only: gitMedussa writes nothing into a repository, not even Git's commit-graph file.

## Context

Git's commit-graph file makes ordered history walks fast: the stack research measured the first line of a topo-ordered walk of git/git at 62 to 68 ms with the file and 544 to 550 ms without it. Many repositories lack the file. gitMedussa could create it, but milestone 1 is a read-only viewer ([ADR-0024](0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

- **Create the file** (`git commit-graph write --reachable`), automatically or from a button on the hint. Decided against on 2026-12-04: "Copy button only; milestone 1 stays read-only."
- **Show a hint with the command** (taken), with a copy button (decided 2026-12-04, built in iteration 2).

## Decision

> When the commit-graph file is missing, the history loads slower and, when the history has 10,000 commits or more (the maintainer's decision of 2026-12-05), the application shows a hint with the Git command that creates it. It does not create the file itself. Measured on the Mac, first commit after about 65 to 95 ms with the file and 520 to 630 ms without it (`spikes/git-cost/README.md`).

## Consequences

- A repository without the file loads slower until the user runs the command.
- The rule extends to all reads: no index refresh, no lock files, no reflog writes ([ADR-0080](0080-threat-model-for-reading-a-repository.md)); reads take no optional locks.

## As built

See [Loading the history](../../architecture/loading-history.md) and [`spikes/git-cost/README.md`](https://github.com/davidbejar/gitmedussa/blob/main/spikes/git-cost/README.md) for the measurement.

## Related

- [ADR-0024](0024-build-milestone-1-as-a-read-only-viewer.md), [ADR-0080](0080-threat-model-for-reading-a-repository.md).

Moved from the old decisions file: Decided table, row "Milestone 1 never writes into a repository". The [source map](source-map.md) lists where every part of that file went.
