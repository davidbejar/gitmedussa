# ADR-0010: Research, then design, then architecture, then the roadmap

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The start of the project |

This record fixes the order of the project's first steps: research, a design round, architecture decisions, then the roadmap.

## Context

A Git client can be built in many ways. Starting from the code would fix choices before the features, the look and the constraints were known. The maintainer set the order in which the project would reach its first line of product code.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> 1. Research the early versions of GitKraken (features, UX, UI).
> 2. Design round: agree the features, look and feel, and UX with the maintainer.
> 3. Architecture and framework decisions.
> 4. Roadmap and the content of the first iterations.

`CLAUDE.md` records, since 2026-12-03: "Steps 1 to 3 are done. The roadmap is docs/roadmap.md."

## Consequences

- The research documents ([early GitKraken research](../../research/early-gitkraken-features-and-design.md), [stack research](../../research/desktop-git-client-stack-options.md)) and the design decisions came before the technology records ([ADR-0013](0013-write-the-core-in-rust.md) onwards).
- The roadmap of 2026-12-03 follows the architecture decisions and the approved design.

## As built

The order is in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md); the result is the [roadmap](../../roadmap.md).

## Related

- [ADR-0024](0024-build-milestone-1-as-a-read-only-viewer.md) (the milestones the roadmap sets).

Moved from the old decisions file: `CLAUDE.md`, Process order. The [source map](source-map.md) lists where every part of that file went.
