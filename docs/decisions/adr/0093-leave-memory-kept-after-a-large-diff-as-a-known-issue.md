# ADR-0093: Leave the memory kept after a large diff as a known issue on macOS

| Field | Value |
|---|---|
| Status | Accepted (parts are working choices, marked in the Decision) |
| Date | 2026-12-09 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 3 |

This record leaves the memory that macOS keeps after a large diff is closed as a known issue: nothing is built for it.

## Context

After a large diff closes, the program frees its buffers but the macOS allocator keeps the pages. Iteration 2 had measured it (row "Memory after a large diff (macOS)" of the iteration 2 table):

> The heap is freed (live heap 5.1, 43.6 and 5.1 MB over five cycles, with a counting allocator in tests) but the process footprint stays above its starting level. A review with the real worker on a 200,000-line file: 27.1 MB before any diff, then about 15, 22 and 26.5 MB above that after cycles, then flat. The official benchmark (a different run, 100,000-commit repository open): 95.4 MB before, 97.5, 122.2, 115.4, 122.8 and 114.0 MB closed. Both show the macOS allocator keeping freed buffers. Presizing buffers is an open question. This is in iteration 3 (decided 2026-12-06).

Item 2 of 2026-12-08 asked for an investigation ([ADR-0081](0081-investigate-memory-kept-by-refresh-and-large-diffs.md)).

Answered by the maintainer in the question dialog, after the fixes packages and the memory
investigation. What stands under "decided" is the maintainer's answer. Anything else is labelled.

## Options considered

From the memory investigation: an arena, or mapping buffers of 64 KiB and more, would return the memory at once. Option 2, chosen, was to leave it as a known issue.

## Decision

**Memory kept after a large diff is closed.** The maintainer's answer, verbatim: "2 and document
that behavior in windows is unknown but maybe try to make an educated guess and document the
assumed behavior." Option 2 was: leave it as a known issue (no arena, no mmap). Decided:

- Known issue on macOS, nothing built. The allocator keeps about 48 MB after a diff of 200,000
  lines is closed (measured by the memory investigation). Only an arena, or mapping buffers of
  64 KiB and more, would return it at once. Neither is built.
- Windows: not measured.

Working choice, not part of the decision: the assumed behaviour on Windows, written as the
maintainer asked. It is an assumption. The Windows heap is expected to return blocks above roughly
0.5 to 1 MB to the system when they are freed, so the large buffers of a big diff should be
returned and the effect should be smaller than on macOS. To verify on a real Windows machine.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- About 48 MB could stay with the process on macOS after a 200,000-line diff (the figure of 2026-12-09; the 0.5.1 figures are under As built).
- Windows behaviour is an assumption to verify on a real Windows machine.

## As built

Nothing was built for this. See [Memory](../../architecture/memory.md).

48 MB was the figure when this was decided (2026-12-09). The 0.5.1 benchmark opened and closed the 200,000-line forced diff five times and measured a footprint of 80.2 MB before any diff and 136.0 to 144.9 MB after closing it, 56 to 65 MB more. Its summary says the allocator on macOS does not give freed, grown buffers back to the system ([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md)). Windows behaviour is still an assumption.

## Related

- Supersedes the diff part of [ADR-0081](0081-investigate-memory-kept-by-refresh-and-large-diffs.md).

Moved from the old decisions file: Decisions of 2026-12-09 (close-out), memory kept after a large diff. The [source map](source-map.md) lists where every part of that file went.
