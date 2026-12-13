# ADR-0022: Use GPUI for the interface

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-02 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 0 |

This record chooses GPUI, the GPU-drawn UI framework of the Zed editor, for gitMedussa's interface.

## Context

The toolkit was to be chosen by measuring the same throwaway probe, a commit graph on a 100,000-commit repository, in GPUI and in Slint ([ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md)). The probes were measured on the maintainer's Mac (Apple M1 Pro, 120 Hz display). The quieter run, `mac-20261201-2258`, gave ([probe results](../../research/ui-toolkit-probe-results.md)):

| Pass mark | GPUI | Slint, default renderer (femtovg, OpenGL) |
|---|---|---|
| First rows under 300 ms, warm | Pass: max 235 ms, median 215 ms | Fail: max 529 ms, median 497 ms |
| Under 100 MB idle (`footprint`) | Pass: max 93.9 MB | Fail: 167.6 to 209.1 MB, median 167.9 MB |
| Under 10% growth in five minutes | Pass: -5.0% | Pass: -1.2% |
| 95% of scroll frames on time (120 Hz) | Fail: 85.96 to 88.83% | Pass: min 98.66% |
| No frame over 33 ms | Fail: 0, 2, 2, 1, 1 per run | Pass: 0 in all five runs |

Cold start, drag onto a row, the right-click menu and anything on Windows were not measured. Release binaries were 15.0 MB (GPUI) against 19.8 MB (Slint) on macOS arm64.

## Options considered

- **GPUI.** For: passed start-up, idle memory and growth; the fullest integration list on record (drag with `can_drop`, native menus, file dialogs, lists, IME); Zed ships it on both systems. Against: missed both frame-timing marks; the crates.io release was stale, so the product tracks a git revision with "often breaking changes"; it ships few ready-made parts.
- **Slint.** For: passed both frame marks; stable 1.x releases. Against: missed start-up and idle memory at its default renderer; in the probe the branch lines look stepped, each row's segment about a pixel off (whether from the probe's code or the toolkit was not investigated); no code-editor or diff widget.
- **Stop and reconsider** (Tauri or two native front ends), which the decision rule required when both candidates miss a mark.

## Decision

> GPUI. The maintainer is happy with how it runs, judged further measuring to be effort spent on edge cases of very large repositories that most people will not notice, and prefers how GPUI draws the commit graph: in the Slint probe the branch lines look stepped, on Windows and on the Mac. Read strictly, the probe decision rule said "both fail: stop and reconsider" (GPUI missed the two frame-timing marks, Slint missed start-up and idle memory). The maintainer set the frame-timing marks aside for GPUI after watching it scroll, judging them stricter than the goal needs. This is a maintainer decision that overrides the rule, not a clean pass. Numbers and caveats: [UI toolkit probe results](../../research/ui-toolkit-probe-results.md).

## Consequences

- Frame timing is recorded every iteration but does not gate ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)).
- GPUI is tracked at a pinned Zed commit, and moving the pin is a decision of its own ([ADR-0040](0040-pin-gpui-to-one-zed-commit.md), [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md)).
- The probe had to build its own text input, menus, scrollbar and diff view; the product does the same ([ADR-0039](0039-build-the-ui-parts-ourselves-on-gpui.md)).
- Subagents writing GPUI code need project skills, because GPUI is documented mostly by its source ([ADR-0032](0032-give-agents-rust-analyzer-and-gpui-skills.md)).
- Some limits come from GPUI itself: no menu bar on Windows at the pin ([ADR-0062](0062-use-the-native-menu-bar-on-macos-only.md)), the title bar ([ADR-0111](0111-force-the-native-windows-title-bar-dark.md)), the third window drawable ([ADR-0099](0099-postpone-the-third-window-drawable.md)).

## As built

The application crate `gitmedussa` is built on GPUI ([`crates/gitmedussa`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa)); see [The interface on GPUI](../../architecture/ui-gpui.md).

## Related

- [ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md) (the method and its rule), [ADR-0039](0039-build-the-ui-parts-ourselves-on-gpui.md), [ADR-0040](0040-pin-gpui-to-one-zed-commit.md).

Moved from the old decisions file: Decided table, row "UI toolkit". The [source map](source-map.md) lists where every part of that file went.
