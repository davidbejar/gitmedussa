# ADR-0091: Reduce the memory a refresh keeps at the source, with no separate zone

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-09 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 3 |

This record reduces the memory a refresh keeps by using smaller buffers in the comparison load, and builds no separate memory zone.

## Context

Item 1 of 2026-12-08 asked for the cause of a one-time memory step after the first refresh that reads history (about 2 to 4.5 MB), and for a memory zone for the loader ([ADR-0081](0081-investigate-memory-kept-by-refresh-and-large-diffs.md)). The investigation measured that a separate zone returned nothing.

## Options considered

- **A separate memory zone for the loader**, the 2026-12-08 plan. Measured: it returned nothing.
- **Reduce at the source** (taken): smaller or reused buffers, with a speed check.
- An arena or `mmap`: not built.

## Decision

Answered by the maintainer in the question dialog. It replaces the zone part of item 1 of the
decisions of 2026-12-08 ("give the loader its own memory zone"): the investigation measured that a
separate zone returned nothing.

- **1.** Reduce at the source, no zone: smaller or reused buffers for the history load that a refresh
  compares with the rows shown, with a speed check so a refresh does not get slower.

## Consequences

- Memory above the first load after refreshes fell, with no loss of speed (see As built).
- Smaller batches for the first load and a rebuild were to be measured first, in the fix round (item 11 of [ADR-0096](0096-answer-iteration-3s-open-questions.md)).

## As built

How package H built it (a working choice, not part of the decision):

- No arena, mmap or other allocator was built.
- A comparison load reads the whole history and keeps none of it, so its batches after the first
  are cut to 512 commits instead of 4,096 (`COMPARE_BATCH`). Rows and result are the same. The
  first load of a repository and a rebuild that fills the visible store keep the full size.
- The size is a field of the running load that its consumer can change
  (`LoadHandle::set_compare_batches`). A session sets it when it becomes a comparison and sets it
  back when the comparison turns into a rebuild; batches already started by then stay small.
- Measured on the 100,000-commit synthetic repository, Apple M1 Pro, footprint above the first
  load at rest (4 runs of 30 refreshes, 1 s rest after each step): after the first comparison
  refresh +0.46 to +0.53 MB instead of +1.57 to +1.66 MB; after 10 refreshes +0.77 to +0.85 MB
  instead of +1.97 to +4.68 MB; after 30 refreshes +0.39 to +0.51 MB instead of +0.62 to
  +5.00 MB. Time of a comparison load, 36 runs alternating old and new on a quiet machine: median
  596.5 ms against 599.5 ms (quartiles 590.5 to 603.4 ms against 590.7 to 605.3 ms): no slower.

Code: [`crates/gitmedussa-core/src/load/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/mod.rs); see [Memory](../../architecture/memory.md) and [Loading the history](../../architecture/loading-history.md).

## Related

- Supersedes the zone part of [ADR-0081](0081-investigate-memory-kept-by-refresh-and-large-diffs.md).

Moved from the old decisions file: Decision of 2026-12-09: memory kept by a refresh. The [source map](source-map.md) lists where every part of that file went.
