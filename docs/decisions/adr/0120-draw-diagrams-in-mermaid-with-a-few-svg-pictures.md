# ADR-0120: Draw diagrams in Mermaid, with a few hand-drawn SVG pictures

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Documentation |
| Applies from | The documentation push (0.5.1) |

This record draws the site's diagrams in Mermaid, inside the pages, with a few hand-drawn SVG pictures for the key ones.

## Context

Part of the nine documentation decisions of 2026-12-13 ([ADR-0114](0114-rewrite-the-readme-for-a-newcomer.md)). Architecture pages need diagrams that can be kept up to date with the text.

## Options considered

The record names no alternatives.

## Decision

- **7.** **Diagrams.** Mermaid in the pages, plus a few hand-drawn SVG pictures for the key ones.

## Consequences

- Mermaid is vendored in the site, so a page makes no request to another host ([The documentation site](../../development/documentation-site.md)).

## As built

See [The documentation site](../../development/documentation-site.md).

## Related

- [ADR-0118](0118-publish-a-documentation-site-with-mkdocs.md).

Moved from the old decisions file: Decisions of 2026-12-13, item 7. The [source map](source-map.md) lists where every part of that file went.
