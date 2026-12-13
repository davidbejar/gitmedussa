# ADR-0116: Link technical detail from the README instead of showing it

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Documentation |
| Applies from | The documentation push (0.5.1) |

This record keeps benchmark gates, measures and methods out of the README and links to them instead.

## Context

Part of the nine documentation decisions of 2026-12-13 ([ADR-0114](0114-rewrite-the-readme-for-a-newcomer.md)). The figures matter to the project, but a newcomer needs the plain claim first.

## Options considered

The record names no alternatives.

## Decision

- **3.** **Technical detail is linked, not shown, in the README.** Benchmark gates, measures and methods
  are linked from it. "Lightning fast, low memory" in plain words is enough there.

## Consequences

- The detail lives on the site's Performance pages ([Performance overview](../../performance/overview.md)).

## As built

See [Performance overview](../../performance/overview.md).

## Related

- [ADR-0114](0114-rewrite-the-readme-for-a-newcomer.md), [ADR-0118](0118-publish-a-documentation-site-with-mkdocs.md).

Moved from the old decisions file: Decisions of 2026-12-13, item 3. The [source map](source-map.md) lists where every part of that file went.
