# DES-0146: The window's size and position, remembered between launches, are placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2027-01-01) |
| Decided by | The maintainer (the design: interview for iteration 7, 2027-01-01) |
| Area | Layout |
| Applies from | The second further feature iteration (version 0.7.0, [ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)) |

## Context

Early GitKraken 2.4 (one of the releases 2.3.0 to 2.5.0, 3 April to 2 May 2017) remembered fullscreen and the window position; the research does not mention the window size ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa 0.5.1 opens its window at 1,280 by 800 points in the centre of the screen at every launch (`main_window_options` in [`main_window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window.rs)); the panel sizes are remembered ([Settings](../../guide/settings.md#what-gitmedussa-remembers)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 remembers the window's size and position between launches.

## Later decision (2027-01-01)

The maintainer chose "Size only, always centred", which was not the recommended option. The window's **size** is remembered between launches, and the window always opens centred. Its **position is not remembered**. This narrows the "size and position" decided above; the title and the file name keep the old words, because they are permanent. How it was built is under [As built](#as-built).

## Consequences

The design was decided in the interview of 2027-01-01 and is stated under the later decision above. It is planned for [iteration 7](../../project/iterations/iteration-7.md).

## As built

Built in package P7 of [iteration 7](../../project/iterations/iteration-7.md), as the later decision states: the size only, the window always centred.

- The settings file keeps `window.size = <width>x<height>`: the window's content, without the title bar, in unscaled points. It is absent until the window has been resized.
- The size is read 400 ms after the window's bounds stopped changing, and then saved like any other change (one more 400 ms pause). Closing the window and quitting read it at once.
- A missing value, or one that is not two numbers, or is below the smallest window (1,000 by 600 points) or over 16,384 points, opens the window at 1,280 by 800.
- A saved size larger than the screen's usable area is cut to it, never below the smallest window. The saved value stays as it was until the window is resized.
- A maximised or full-screen window is not saved; the last size from before it stays.
- On Windows, a resize the program itself makes right after the open, to get the content size it asked for, is not saved.

The choices about a saved size larger than the screen and about a maximised or full-screen window are the orchestrator's conservative ones; the maintainer has not answered them, and they are open.

Limits:

- A window tiled by macOS or snapped by Windows is not reported as maximised by GPUI, and is saved as an ordinary size.
- On macOS a window that fills the usable area may be reported as zoomed, and its size is then not saved.
- The default of 1,280 by 800 is not fitted to a screen smaller than it; only a saved size is.
- An earlier version skips the key, and drops it the next time it writes the settings file.
- Nothing has been tried on a real window of macOS or Windows.

Two pieces are untested, as code the test platform cannot observe ([ADR-0043](../adr/0043-allow-untested-code-the-test-platform-cannot-observe.md)), both in `launch` in `lib.rs`: the call that fits the window and its frame to the screen, and on Windows the correction of the content's size, with the call that says the correction is not the user's.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
