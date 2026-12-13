# ADR-0073: Use our own thin calls to the operating system for file watching, not `notify`

| Field | Value |
|---|---|
| Status | Accepted (confirmed 2026-12-09; Windows not measured) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 3 |

This record watches files with the product's own thin calls to the operating system, FSEvents on macOS and `ReadDirectoryChangesW` on Windows, instead of the `notify` crate.

## Context

The pick rule ([ADR-0067](0067-pick-the-watcher-by-measurement.md)) said: lower idle memory wins; within 1 MB, fewer dependencies. Iteration 3's package 3 built a throwaway probe (`tools/watch-probe/`) with three release binaries (baseline, `notify` 9.0.0, native) and measured them on the benchmark repository ([watcher comparison](../../architecture/watcher-comparison.md)).

## Options considered

- **The `notify` crate.** For: the more mature path on Windows. Against: about 0.5 MB more physical footprint (2.2 MB against 1.7 MB); 4 new crates on macOS and 3 on Windows; 3 added threads; about 14 context switches a second at idle.
- **Own thin calls** (taken). For: no new crate; 1 thread on Windows and none of ours on macOS; no context switches at idle in 20 seconds. Against: the product owns a small amount of `unsafe` code (about 100 lines on macOS); the Windows code was only compiled and self-checked in CI.

## Decision

From the old "Decided" table, row "File watcher":

> Our own thin calls to the operating system, not the `notify` crate: FSEvents on macOS (one stream on a dispatch queue, no thread of ours), `ReadDirectoryChangesW` on Windows (one thread, one handle for the whole tree, 64 KiB buffer). Picked by measurement under the maintainer's rule of 2026-12-06: on the benchmark repository `notify` costs about 0.5 MB more physical footprint (2.2 MB against 1.7 MB, three runs each), which is within 1 MB, so the option with fewer dependencies wins (none new, against 4 new crates on macOS and 3 on Windows). `notify` also adds 3 threads instead of 1 and makes about 14 context switches a second at idle, the native option none. Method and figures: [watcher-comparison.md](../../architecture/watcher-comparison.md). Open for the maintainer: the cost of owning the unsafe calls, and Windows code that was only compiled and self-checked in CI, not run here.

The open point at the end of the quote was closed on 2026-12-09 (see the status). Confirmed on 2026-12-09: "Rule and pick stand" ([ADR-0096](0096-answer-iteration-3s-open-questions.md), item 1). Windows stays unmeasured.

## Consequences

- The product owns `unsafe` system calls on both systems.
- Watcher limits come from the systems themselves: network volumes refused, 8.3 short names on Windows, a repository folder that cannot be deleted while open on Windows ([ADR-0085](0085-accept-the-watchers-known-limits.md)).

## As built

[`crates/gitmedussa-core/src/watch/macos.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/macos.rs), [`crates/gitmedussa-core/src/watch/windows.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/windows.rs); the probe is [`tools/watch-probe`](https://github.com/davidbejar/gitmedussa/tree/main/tools/watch-probe). See [The file watcher](../../architecture/watcher.md).

The code differs from the decision's words for Windows: `ReadDirectoryChangesW` runs on one thread of ours with one directory handle for each watched folder, one for an ordinary repository, and a 64 KiB buffer each ([`crates/gitmedussa-core/src/watch/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/mod.rs)).

## Related

- [ADR-0067](0067-pick-the-watcher-by-measurement.md), [ADR-0085](0085-accept-the-watchers-known-limits.md).

Moved from the old decisions file: Decided table, row "File watcher". The [source map](source-map.md) lists where every part of that file went.
