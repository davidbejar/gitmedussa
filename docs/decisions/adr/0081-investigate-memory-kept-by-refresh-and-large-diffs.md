# ADR-0081: Investigate the memory kept after a refresh and a large diff, and try a separate memory zone

| Field | Value |
|---|---|
| Status | Superseded by [ADR-0091](0091-reduce-refresh-memory-at-the-source.md) and [ADR-0093](0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md) |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 3 |

This record, from the interview of 2026-12-08, asked for two memory investigations: the memory kept after a refresh that reads history, and the memory kept after a large diff closes. Both parts were later replaced by narrower decisions.

## Context

Iteration 3's measurements showed two kinds of memory that the process keeps after work is done: a one-time step of about 2 to 4.5 MB after the first refresh that reads history, and about 40 MB after a large diff closes. Both are freed by the program but kept by the macOS allocator. The idle memory gate was 100 MB at the time ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)).

Answered by the maintainer in an interview after packages 8, 10b, 10c and 15. These are decisions,
except where an item says it stays a proposal (the threat model, item 31).
Items marked "fixes package" are new packages inside iteration 3, before its
close-out. The maintainer gave the go for them on 2026-12-08 and they are built; the
[iteration 3 page](../../project/iterations/iteration-3.md) says which package built which item.

## Options considered

The record names no alternatives at this stage. The investigation was to measure what a separate memory zone returns to the system.

## Decision

**Memory**

- **1.** The one-time memory step after the first refresh that reads history (about 2 to 4.5 MB, kept by
  the allocator): look for the cause in the loader and reduce it if possible; in any case give the
  loader its own memory zone.
- **2.** Memory kept after closing a large diff (about 40 MB, partly returned after 20 s): one
  investigation covers the loader and the diff path together. Find where the pages are kept,
  measure what a separate zone for each returns to the system, and build it where it measurably
  works. If a zone cannot capture a dependency's allocations, the measured options go back to the
  maintainer.

## Consequences

- The investigation measured that a separate zone returned nothing. The zone part of item 1 was replaced on 2026-12-09 by "reduce at source, no zone" ([ADR-0091](0091-reduce-refresh-memory-at-the-source.md)).
- The diff part became a known issue on macOS on 2026-12-09 ([ADR-0093](0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md)).

## As built

See [Memory](../../architecture/memory.md).

## Related

- Superseded by [ADR-0091](0091-reduce-refresh-memory-at-the-source.md) and [ADR-0093](0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md).

Moved from the old decisions file: Decisions of 2026-12-08, items 1 and 2. The [source map](source-map.md) lists where every part of that file went.
