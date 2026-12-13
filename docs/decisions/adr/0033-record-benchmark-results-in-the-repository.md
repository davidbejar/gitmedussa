# ADR-0033: Record benchmark results in the repository

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 0 |

This record keeps every benchmark result in the repository, one folder per iteration attempt.

## Context

The gates are checked once per iteration on the maintainer's Mac ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)), and the roadmap says the figures are committed to the repository. The reasoning for the location is not recorded.

## Options considered

The record names no alternatives. The location was a proposal of the roadmap, settled in iteration 0 (package f).

## Decision

> Results are recorded in the repository under `docs/benchmarks/`, one folder per iteration attempt, with an index in its README. See [docs/benchmarks/README.md](../../benchmarks/README.md).

## Consequences

- Each attempt folder holds `machine.json`, `launches.jsonl`, the product's `runs/*.json`, and `summary.json` and `summary.md` from the analyser.
- The script checks the result folder for personal data ([`tools/bench/privacy-check.sh`](https://github.com/davidbejar/gitmedussa/blob/main/tools/bench/privacy-check.sh)); the check once stopped a run with exit code 12 ([ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md)).

## As built

See [the benchmark document](../../benchmarks/README.md) and [Results](../../performance/results.md).

## Related

- [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md).

Moved from the old decisions file: Decided table, row "Benchmark results". The [source map](source-map.md) lists where every part of that file went.
