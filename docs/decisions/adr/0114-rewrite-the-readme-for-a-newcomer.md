# ADR-0114: Rewrite the README for a developer who has never heard of the tool

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Documentation |
| Applies from | The documentation push (0.5.1) |

This record rewrites the README for a developer who has never heard of gitMedussa, and gives the way the project is built equal weight.

## Context

The maintainer judged the old README low quality: wrong order, assumed knowledge, too technical. This is the first of nine decisions the maintainer made on 2026-12-13 for a documentation push on version 0.5.1:

Decided by the maintainer on 2026-12-13, for a documentation-only push on version 0.5.1 (no change
to the application's behaviour and no version change). A later package of the push turns these
entries, and the older ones in this file, into numbered decision records.

"This file" is the old decisions file; these records are the result.

## Options considered

The record names no alternatives.

## Decision

- **1.** **README.** It is rewritten for a developer who has never heard of the tool: what it is, a
  picture, what you can do with it, why it is fast in plain words, how to get it. Then, with equal
  weight, how the project is built by one maintainer with AI agents. The old README was judged low
  quality: wrong order, assumed knowledge, too technical.

## Consequences

- The README leads with what the tool is and what you can do with it; technical detail moves to the documentation site ([ADR-0116](0116-link-technical-detail-from-the-readme.md), [ADR-0118](0118-publish-a-documentation-site-with-mkdocs.md)).

## As built

The README is rewritten by a package of the documentation push.

## Related

- [ADR-0115](0115-write-in-a-confident-plain-voice.md) to [ADR-0122](0122-give-the-technical-pages-a-high-level-of-detail.md): the other decisions of the same day.

Moved from the old decisions file: Decisions of 2026-12-13, item 1. The [source map](source-map.md) lists where every part of that file went.
