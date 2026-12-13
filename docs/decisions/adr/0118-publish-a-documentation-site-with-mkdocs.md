# ADR-0118: Publish a documentation site with MkDocs and Material on GitHub Pages

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Documentation |
| Applies from | The documentation push (0.5.1) |

This record publishes a documentation site built with MkDocs and the Material theme on GitHub Pages, in five parts.

## Context

Part of the nine documentation decisions of 2026-12-13 ([ADR-0114](0114-rewrite-the-readme-for-a-newcomer.md)). The project's documents were Markdown files spread over the repository, readable on GitHub but without navigation, search or a structure for a newcomer.

## Options considered

The record names no alternatives.

## Decision

- **5.** **A documentation site.** MkDocs with the Material theme, published on GitHub Pages by a
  workflow. Parts: User guide; Architecture; Performance; Development and method; Security (how
  the application handles your data, a threat model, releases and supply chain; no
  vulnerability-reporting page).

## Consequences

- The site is built with `mkdocs build --strict` in CI and deployed by a workflow on every push to main.
- What follows Material for MkDocs after its announced end of life is not decided.

## As built

How the site is built, checked and published: [documentation-site.md](../../development/documentation-site.md).

The workflows are [`.github/workflows/docs.yml`](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/docs.yml) and [`.github/workflows/pages.yml`](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/pages.yml); the configuration is [`mkdocs.yml`](https://github.com/davidbejar/gitmedussa/blob/main/mkdocs.yml).

## Related

- [ADR-0119](0119-record-one-numbered-record-per-decision.md), [ADR-0120](0120-draw-diagrams-in-mermaid-with-a-few-svg-pictures.md), [ADR-0121](0121-move-documents-freely-and-lose-nothing.md), [ADR-0122](0122-give-the-technical-pages-a-high-level-of-detail.md).

Moved from the old decisions file: Decisions of 2026-12-13, item 5. The [source map](source-map.md) lists where every part of that file went.
