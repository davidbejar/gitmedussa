# ADR-0030: Trial `gpui-component` before adopting it

| | |
|---|---|
| Status | Accepted (carried out; the outcome is [ADR-0039](0039-build-the-ui-parts-ourselves-on-gpui.md)) |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 0 |

This record gave `gpui-component`, a component library for GPUI by Longbridge, a short trial before any adoption.

## Context

GPUI ships few ready-made parts ([ADR-0022](0022-use-gpui-for-the-interface.md)). A component library could save work on text inputs, menus, scrollbars and lists, but it could also cost start-up time, memory and binary size, and it pins its own GPUI.

## Options considered

The record names no alternatives. The roadmap proposed the trial's rule for "small cost": at most about 10 MB more idle memory, 30 ms more start-up and 5 MB more binary than the probe.

## Decision

> `gpui-component` (Longbridge) gets a time-boxed trial first, at the start of iteration 0, in `spikes/trial-gpui-component/` as one last probe. It is adopted only if the cost is small.

## Consequences

- The trial ran first in iteration 0, alone, because the GPUI pin depended on its outcome.
- Against an empty GPUI window the library was outside all three limits: about +177 ms start-up, +11 to 17 MB idle memory and +12.7 MB stripped binary. It was not adopted ([ADR-0039](0039-build-the-ui-parts-ourselves-on-gpui.md)).
- It was the last probe; `spikes/` is frozen after it ([ADR-0020](0020-keep-probe-code-as-frozen-reference.md)).

## As built

The trial is [`spikes/trial-gpui-component`](https://github.com/davidbejar/gitmedussa/tree/main/spikes/trial-gpui-component).

## Related

- Outcome: [ADR-0039](0039-build-the-ui-parts-ourselves-on-gpui.md).

Moved from the old decisions file: Decided table, row "Component library trial before adoption". The [source map](source-map.md) lists where every part of that file went.
