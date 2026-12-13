# ADR-0001: Put speed and low memory first, the interface second, one codebase third

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | The start of the project |

This record sets the order in which every later choice in the project is weighed: speed and memory first, the look and feel second, a single codebase for both systems third.

## Context

gitMedussa is a desktop Git client for Windows and macOS, inspired by the early, free versions of GitKraken: a visual commit graph across many branches, who committed what, right-click actions, diff, blame and history. Desktop Git clients are often slow and heavy on large repositories. Before any technology was chosen, the maintainer wrote down which qualities win when they conflict, so that every later trade-off (toolkit, Git engine, memory budget, platform support) could be judged against one ranking.

## Options considered

The record names no alternatives.

## Decision

In order, as written in `CLAUDE.md`:

> 1. **Efficiency and speed.** Very low memory use, lightning-fast start and interaction, careful memory and thread management. This outranks everything below.
> 2. **A beautiful interface.** The look and feel is a core feature, not a finish.
> 3. **One codebase for Windows and macOS**, released for both with minimum effort, as long as it does not cost efficiency or speed.

## Consequences

- Speed and memory are measured, not assumed: the performance target ([ADR-0002](0002-design-for-100000-commits-and-hundreds-of-branches.md)), the toolkit probes ([ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md)) and the per-iteration gates ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)) all follow from priority 1.
- Choices that cost memory need a measured case: for example syntax colouring is kept out of milestone 1 until it is measured against the memory budget ([ADR-0031](0031-leave-syntax-colouring-out-of-milestone-1.md)), and the file watcher was picked on idle memory ([ADR-0067](0067-pick-the-watcher-by-measurement.md)).
- A shared codebase is wanted but not at any price: a platform-specific path is acceptable where it is faster or lighter, as with the native file watcher calls ([ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md)).
- The reasoning behind the ranking itself is not recorded beyond the text above.

## As built

The priorities stand at the top of [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md), which every Claude Code session in the repository reads. The [Architecture overview](../../architecture/overview.md) explains how they shape the structure.

## Related

- [ADR-0002](0002-design-for-100000-commits-and-hundreds-of-branches.md) the performance target that makes priority 1 measurable.
- [ADR-0013](0013-write-the-core-in-rust.md) and [ADR-0022](0022-use-gpui-for-the-interface.md): the language and toolkit chosen under these priorities.
- Recorded in the first commit of the repository (`d4e0fca3`, 2026-11-30).

Moved from the old decisions file: `CLAUDE.md`, Project priorities. The [source map](source-map.md) lists where every part of that file went.
