# ADR-0021: Allow untested interface code in probes, and only there

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Testing |
| Applies from | The toolkit probes |

This record limits the test-first exception for throwaway probes: shared core code stays test-driven, one interface behaviour per probe is written test-first, and the rest may be untested.

## Context

The probes had to be built fast to compare toolkits ([ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md)), yet one question the comparison had to answer was how test-first interface work goes in each toolkit. A full test suite for throwaway code would waste effort; no tests at all would leave that question unanswered.

## Options considered

The record names no alternatives.

## Decision

> Shared core code is test-driven as usual. Each probe has one interface behaviour written test-first (drag a row onto a row); the rest of the probe UI is untested throwaway code. This exception covers probes and spikes only.

`CLAUDE.md` words it as: "**Probes and spikes are one exception.** In throwaway code under `spikes/`, shared core code is still test-driven, each probe has one interface behaviour written test-first, and the rest may be untested. Any exception beyond these two needs the maintainer's explicit approval, asked for beforehand."

## Consequences

- Every other exception needs the maintainer's approval in advance; the one granted so far is [ADR-0043](0043-allow-untested-code-the-test-platform-cannot-observe.md).

## As built

The probes are under [`spikes`](https://github.com/davidbejar/gitmedussa/tree/main/spikes).

## Related

- Amends [ADR-0009](0009-develop-test-first.md); [ADR-0043](0043-allow-untested-code-the-test-platform-cannot-observe.md).

Moved from the old decisions file: Decided table, row "Testing in probes"; `CLAUDE.md`, Methodology. The [source map](source-map.md) lists where every part of that file went.
