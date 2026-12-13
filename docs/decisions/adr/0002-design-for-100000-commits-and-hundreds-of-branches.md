# ADR-0002: Design and test for 100,000 commits and hundreds of branches

| | |
|---|---|
| Status | Accepted; amended by [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md) |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | The start of the project |

This record fixes the scale at which gitMedussa must stay fast: about 100,000 commits and hundreds of branches.

## Context

Priority 1 ([ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md)) asks for lightning-fast start and interaction. This record ties it to a size of repository. For scale, the stack research measured git/git at 86,478 commits and the Linux kernel at 1,509,187 commits ([stack research](../../research/desktop-git-client-stack-options.md)). Why roughly 100,000 commits was chosen is not recorded.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> **Performance target.** The application must stay lightning fast on large repositories: roughly 100,000 commits and hundreds of branches. Performance is designed for and tested against that scale.

On 2026-12-03 the same paragraph gained: "At the end of each iteration the main agent runs the benchmark on the maintainer's Mac and records the figures; the gates and the three-attempt rule are in the roadmap." That rule is [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md).

## Consequences

- The benchmark repository is a generated one of 100,000 commits (`synthetic-100k`), and every gate is read on it ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md), [The test repository](../../performance/dataset.md)).
- Designs are judged at that scale: for example the history is streamed so that first rows come before the load ends, and lists are virtualised.
- "Hundreds of branches" led to a second data set with 500 branches and 500 tags ([ADR-0071](0071-benchmark-iteration-3-with-the-watcher-on.md)) and to the batched ahead and behind counts ([ADR-0097](0097-count-ahead-and-behind-in-batches.md)).

## As built

The figures and their method are in [Performance overview](../../performance/overview.md) and [the benchmark document](../../benchmarks/README.md).

## Related

- Amended by [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md) (the end-of-iteration benchmark and its gates) and, through it, [ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md).
- Recorded in the first commit of the repository (`d4e0fca3`, 2026-11-30).

Source: `CLAUDE.md`, Performance target. This decision was not in the old decisions file; it is taken from `CLAUDE.md`, which still holds it.
