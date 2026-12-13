# ADR-0019: Choose the UI toolkit by measuring GPUI and Slint probes against fixed pass marks

| Field | Value |
|---|---|
| Status | Accepted (its decision rule was set aside by [ADR-0022](0022-use-gpui-for-the-interface.md)) |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | The toolkit probes |

This record chooses the UI toolkit by building the same throwaway probe in GPUI and in Slint and measuring both against marks agreed beforehand.

## Context

The stack research found no trustworthy cross-toolkit data on idle memory, cold start or 100,000-row scrolling on Windows or macOS. It recommended a measured spike of about 15 working days across four candidates (GPUI, Slint, Avalonia 12 with NativeAOT, Tauri 2) and proposed thresholds for the maintainer to confirm: warm start under 300 ms, cold under 1 s, under 100 MB idle, under 10 percent growth after scrolling, p95 frames within one refresh interval and no frame over 33 ms ([stack research](../../research/desktop-git-client-stack-options.md)). With a Rust core chosen ([ADR-0013](0013-write-the-core-in-rust.md)), the two Rust GPU-drawn toolkits went into the probe. Why Avalonia and Tauri were not probed is not recorded.

## Options considered

- **Measure, then choose** (taken), as the research proposed.
- **Choose on the reading alone.** The research argued against it: "every number that would decide it is missing for Windows and macOS".
- The candidates measured were GPUI and Slint. The research's other two spike candidates, Avalonia 12 and Tauri 2, were not.

## Decision

Three rows of the old decisions table, decided on 2026-11-30:

> **How the UI toolkit is chosen.** By measurement: the same small throwaway probe is built in GPUI and in Slint and measured on a Mac and in a Windows 11 ARM virtual machine. Numbers from the virtual machine are indicative only.

> **Probe pass marks (on the Mac, 100,000-commit data).** First drawn rows in under 300 ms warm and under 1 s cold. Under 100 MB of memory idle, and under 10% growth after five minutes of scrolling. 95% of scroll frames within one screen refresh and none over 33 ms. Drag onto a row and the right-click menu work on both systems.

> **Probe decision rule.** A candidate that misses a pass mark on the Mac drops out. If both pass, the maintainer chooses on look and feel, how the test-first behaviour went, and how well Claude worked with each toolkit. If both fail, work stops and Tauri or two native front ends are reconsidered.

## Consequences

- Both probes were built and measured on the Mac; neither passed every mark, and the Windows virtual machine run was not done ([probe results](../../research/ui-toolkit-probe-results.md)).
- Read strictly, the rule said "both fail: stop and reconsider". The maintainer chose GPUI anyway and set the frame-timing marks aside ([ADR-0022](0022-use-gpui-for-the-interface.md)).
- The pass marks became the per-iteration gates, without the frame-timing marks ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)).

## As built

The probes are under `spikes/` ([`spikes/probe-gpui`](https://github.com/davidbejar/gitmedussa/tree/main/spikes/probe-gpui), [`spikes/probe-slint`](https://github.com/davidbejar/gitmedussa/tree/main/spikes/probe-slint)); the protocol and pass marks are in [`spikes/measure/README.md`](https://github.com/davidbejar/gitmedussa/blob/main/spikes/measure/README.md).

## Related

- [ADR-0022](0022-use-gpui-for-the-interface.md) (the outcome), [ADR-0020](0020-keep-probe-code-as-frozen-reference.md) and [ADR-0021](0021-allow-untested-interface-code-in-probes-only.md) (probe code and its tests), [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md) (the gates that followed).

Moved from the old decisions file: Decided table, rows "How the UI toolkit is chosen", "Probe pass marks", "Probe decision rule". The [source map](source-map.md) lists where every part of that file went.
