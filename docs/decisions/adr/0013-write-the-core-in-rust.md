# ADR-0013: Write the core in Rust

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | The start of the project |

This record chooses Rust as the language of the core: Git access, the commit graph and the data.

## Context

Priority 1 is very low memory and fast start ([ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md)). The stack research of 2026-11-30 found no published measurement that settles the stack, but it showed that the language constrains the Git engine: gitoxide exists only as Rust crates, git2-rs is active, while the .NET and Swift bindings to libgit2 lag or are unmaintained. It also found that the graph model itself is small (about 4 MB per 100,000 commits in a struct-of-arrays layout) and that the toolkit baseline, caches and buffers are what cost memory ([stack research](../../research/desktop-git-client-stack-options.md)).

## Options considered

From the stack research's shortlist, which pairs a toolkit, a language and an engine route:

- **Rust**, with GPUI, Slint or Tauri 2 as the interface. For: "a Rust core is the only language that keeps every engine route open and also feeds three of the four spike candidates"; no garbage collector. Against: GPUI tracked an unpublished, breaking `main`; Slint has no code editor widget.
- **C# with Avalonia 12 and NativeAOT.** For: the strongest Git-client precedent (SourceGit, with a graph, about 27 MB), headless UI tests. Against: the .NET runtime floor and garbage collector behaviour were never measured; the engine is limited to the command line or LibGit2Sharp, which lags.
- **C++ with Qt 6.** For: a mature toolkit, native menus, item-view drag and drop. Against: about six months of open-source patches per minor release; commercial GUI automation; memory safety in C++ is a judgement call for one maintainer.
- **Dart with Flutter**, **Kotlin with Compose Multiplatform**, **JavaScript with Electron**: carried serious risk or fell away against priority 1 (garbage collection, start-up, bundle size).

## Decision

> Rust, for the core (Git access, commit graph, data). No garbage collector, the lowest memory floor of the options researched.

## Consequences

- Every engine route stayed open, and the toolkit choice could be made by measurement between two Rust toolkits ([ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md)).
- The core is a plain Rust crate that can be tested without a window ([ADR-0035](0035-split-the-code-into-a-core-and-an-application-crate.md)).
- Rust build times and the cost of owning `unsafe` calls (for example in the file watcher, [ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md)) come with it.

## As built

The core is the crate `gitmedussa-core` ([`crates/gitmedussa-core`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core)); see [Crates](../../architecture/crates.md).

## Related

- [ADR-0022](0022-use-gpui-for-the-interface.md) (GPUI, also Rust), [ADR-0014](0014-let-the-git-program-do-the-git-work.md) (the Git engine).

Moved from the old decisions file: Decided table, row "Core language". The [source map](source-map.md) lists where every part of that file went.
