# ADR-0103: Use `nucleo-matcher` alone, without rayon, for the finder

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 4 (0.4.0) |

This record uses the `nucleo-matcher` crate alone for the fuzzy finder, without the high-level `nucleo` crate and without a rayon thread pool.

## Context

Iteration 4 added a fuzzy finder over branches, tags, files and commands. A good matcher exists in the `nucleo` family; the high-level `nucleo` crate brings a rayon thread pool, which would add threads to an application that keeps them few ([ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md)). Answers of the maintainer at the interview for iteration 4, with a size condition.

## Options considered

From the chosen option: `nucleo-matcher` alone, or the high-level `nucleo` crate with rayon. Other alternatives are not recorded.

## Decision

From the interview for iteration 4:

**Matcher.** The `nucleo-matcher` crate alone, without `nucleo` and without rayon. The package
measures the binary size before and after; more than 300 KB added comes back to the maintainer.
No rayon thread pool in the product.

From "Decision of 2026-12-10 (iteration 4, package 8): the finder's matcher":

The decision (maintainer, 2026-12-10): "nucleo-matcher, no rayon": the `nucleo-matcher` crate
alone, not the high-level `nucleo` crate, and no rayon thread pool in the product. Condition: if
the dependency adds more than 300 KB to the stripped release binary, that comes back to the
maintainer. The rest of this section is the package author's finding, not a decision.

## Consequences

- No rayon pool runs in the product; matching runs on the main thread, well under a millisecond for 5,000 candidates.

## As built

The package author's findings, not decisions:

| Topic | Finding |
|---|---|
| Crate | `nucleo-matcher` 0.3.1 (latest on crates.io; published 2024-02-20), licence MPL-2.0, which is compatible with GPL-3.0 (its section 3.3 allows a combination under the GPL). It declares no minimum Rust version; it builds with the pinned 1.100.1. |
| Dependencies | Only `memchr` (already in the lock file at 2.8.3, so the versions unify) and, optionally, `unicode-segmentation`. The lock file gains one package: `nucleo-matcher`. No `nucleo`, no rayon. |
| Features | Default features off; `unicode-casefold` (smart case) and `unicode-normalization` (`e` finds `é`) on. `unicode-segmentation` is off on purpose: with it the matcher counts graphemes, so match positions would not be character indices. |
| Stripped release binary | Before: 7,421,584 bytes. After, with nothing calling the module: 7,421,584 bytes (+0; the linker drops the unused code). After, with a throwaway call that keeps the matcher and the ranking linked in: 7,570,336 bytes, +148,752 bytes (about 145 KB), under the 300 KB limit. The probe was not committed. |
| rayon | In the lock file and in `cargo tree` through GPUI's `image` crate; no occurrence of the word `rayon` in the stripped binary strings, before or after. |
| Matching time (macOS, release, 5,000 candidates: 500 names, 4,500 paths) | Score all, best of 30: query `d` 157 us, `mw` 175 us, `diff` 346 us, `sync vi` 197 us, `src gra` 591 us, no match 65 us. `top 50` adds 2 to 28 us (the most for an empty query, which has nothing to select); by group the same within 5 us. Well under a millisecond: no slicing is needed on the main thread. Not measured on Windows. |
| Case and accents | Smart case, per query word; normalisation on (one way). |
| Order | `tier`, score, caller's order, shorter text, list position. |

Code: [`crates/gitmedussa-core/src/fuzzy.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/fuzzy.rs); see [Threads and tasks](../../architecture/threads-and-tasks.md).

## Related

- [ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md).

Moved from the old decisions file: Decisions of 2026-12-10, Matcher; Decision of 2026-12-10 (package 8): the finder's matcher. The [source map](source-map.md) lists where every part of that file went.
