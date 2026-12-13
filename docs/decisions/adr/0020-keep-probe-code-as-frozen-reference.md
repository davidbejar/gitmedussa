# ADR-0020: Keep probe code under `spikes/` as frozen reference

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The toolkit probes |

This record keeps the probe code under `spikes/` as frozen reference: it may be read but is not copied into the product or maintained.

## Context

The toolkit probes ([ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md)) and later spikes were throwaway code, written under a test-first exception ([ADR-0021](0021-allow-untested-interface-code-in-probes-only.md)). Their measurement records under `spikes/measure/results/` are the raw data of the toolkit decision ([probe results](../../research/ui-toolkit-probe-results.md)). The decision's own reason is in its last sentence: "The product starts clean and test-first."

## Options considered

The record names no alternatives.

## Decision

> Lives under `spikes/` in this repository. Kept as frozen reference only: it may be read, not copied into the product, and is not maintained. The product starts clean and test-first.

Date in the old table: "2026-11-30, kept as reference 2026-12-03". `CLAUDE.md` says: "`spikes/` is frozen reference code: it may be read, but is not copied into the product."

## Consequences

- The product crates were written from scratch, test-first.
- The spikes keep their own GPUI pin when the product's moves ([ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md)).
- The component trial of iteration 0 was the last probe ([ADR-0030](0030-trial-gpui-component-before-adopting-it.md)).

## As built

See [`spikes/README.md`](https://github.com/davidbejar/gitmedussa/blob/main/spikes/README.md).

## Related

- [ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md), [ADR-0021](0021-allow-untested-interface-code-in-probes-only.md), [ADR-0030](0030-trial-gpui-component-before-adopting-it.md).

Moved from the old decisions file: Decided table, row "Probe code". The [source map](source-map.md) lists where every part of that file went.
