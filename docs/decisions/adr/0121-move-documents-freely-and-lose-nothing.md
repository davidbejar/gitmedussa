# ADR-0121: Move documents freely, lose nothing, and prove no link breaks

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Documentation |
| Applies from | The documentation push (0.5.1) |

This record lets documents be moved, split and renamed freely, on condition that nothing is lost, old paths are updated and a check proves that no link is broken.

## Context

Part of the nine documentation decisions of 2026-12-13 ([ADR-0114](0114-rewrite-the-readme-for-a-newcomer.md)). Building the site means reorganising existing documents that `CLAUDE.md`, code comments, scripts and workflows refer to.

## Options considered

The record names no alternatives.

## Decision

- **8.** **Moving documents.** Existing documents may be moved, split and renamed freely. Nothing is
  lost. Old paths referenced from `CLAUDE.md`, code comments, scripts and workflows are updated,
  and a check proves no link is broken.

## Consequences

- `mkdocs build --strict` checks the links inside the site; [`tools/check-doc-links.py`](https://github.com/davidbejar/gitmedussa/blob/main/tools/check-doc-links.py) checks the links outside it.
- The old decisions file became a short page with its old headings, so that old anchors still resolve, and a source map.

## As built

See [The documentation site](../../development/documentation-site.md) and [the source map](source-map.md).

## Related

- [ADR-0119](0119-record-one-numbered-record-per-decision.md).

Moved from the old decisions file: Decisions of 2026-12-13, item 8. The [source map](source-map.md) lists where every part of that file went.
