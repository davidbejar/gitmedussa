# DES-0146: The window's size and position, remembered between launches, are placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | The second further feature iteration (version 0.7.0, [ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)) |

## Context

Early GitKraken 2.4 (one of the releases 2.3.0 to 2.5.0, 3 April to 2 May 2017) remembered fullscreen and the window position; the research does not mention the window size ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa 0.5.1 opens its window at 1,280 by 800 points in the centre of the screen at every launch (`main_window_options` in [`main_window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window.rs)); the panel sizes are remembered ([Settings](../../guide/settings.md#what-gitmedussa-remembers)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 remembers the window's size and position between launches.

## Later decision (2027-01-01)

The maintainer chose "Size only, always centred", which was not the recommended option. The window's **size** is remembered between launches, and the window always opens centred. Its **position is not remembered**. This narrows the "size and position" decided above; the title and the file name keep the old words, because they are permanent. It is planned for [iteration 7](../../project/iterations/iteration-7.md) and is not built.

## Consequences

The feature is built in one of the further feature iterations of milestone 1 ([ADR-0125](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)); which iteration, and the details of its design, are settled in the interview that precedes that iteration.

## As built

Not built. Window size and placement are among the code the test platform cannot observe, which may be written without a test ([ADR-0043](../adr/0043-allow-untested-code-the-test-platform-cannot-observe.md)); what to save and restore can be tested.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
