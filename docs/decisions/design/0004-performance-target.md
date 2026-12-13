# DES-0004: gitMedussa stays lightning fast at about 100,000 commits and hundreds of branches

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | The design round, before iteration 0 |

## Context

The project's first priority is efficiency and speed: very low memory use and a fast start and response. The research into early GitKraken found that speed was the original's weak point: blank rows while scrolling, slow opening of large repositories, and a graph history bounded at about 2,000 commits in 2017 ([research](../../research/early-gitkraken-features-and-design.md)). A target scale makes "fast" something that can be designed and tested for.

## Options considered

The record names no alternatives.

## Decision

Performance target: Lightning fast at roughly 100,000 commits and hundreds of branches.

## Consequences

Every design is checked against that scale. Several design decisions follow from it directly: the graph loads in the background and rows appear before the load ends, large diffs wait for "Load anyway" ([DES-0026: A very large diff is not loaded until the user chooses "Load anyway"](0026-large-diffs-load-anyway.md)), ahead and behind counts are made after the panel is drawn ([DES-0051: Ahead and behind counts are computed in the background for every tracking branch](0051-ahead-behind-counts.md)), and the right panel's slide animation was not built because the instant change "is fast, which is normally a priority in this project" ([DES-0089: The right panel opens and closes in one frame, with no slide animation](0089-no-right-panel-slide.md)). The speed gates and the benchmark that test the target are described in the [performance section](../../performance/overview.md).

## As built

The benchmark runs on a generated repository of 100,000 commits. The figures of 0.5.1, measured on the maintainer's M1 Pro, are in the [performance results](../../performance/results.md).

## Related

- [DES-0005: The most valued capabilities are the multi-branch graph, right-click actions, diff, blame and history, and drag and drop](0005-most-valued-capabilities.md)
- [DES-0089: The right panel opens and closes in one frame, with no slide animation](0089-no-right-panel-slide.md)

Source: the former design decisions file, section "Product", row "Performance target". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
