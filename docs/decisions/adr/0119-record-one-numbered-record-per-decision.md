# ADR-0119: Record one numbered record per decision

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Documentation |
| Applies from | The documentation push (0.5.1) |

This record replaces the single file of dated decision entries with one numbered record per decision, for architecture and for design.

## Context

Part of the nine documentation decisions of 2026-12-13 ([ADR-0114](0114-rewrite-the-readme-for-a-newcomer.md)). Until then every architecture, technology, testing, release and working-method decision lived in one file of about 1,850 lines, written as dated entries and "as built" notes. A single decision was hard to find, read or link to.

## Options considered

The record names no alternatives.

## Decision

- **6.** **Decision records.** One numbered record per decision (architecture and design): status, date,
  context, options considered, decision, consequences, links.

## Consequences

- This collection of architecture and process records (ADR) and a sibling collection of design records (DES).
- The old file stays as a short page that says where everything went, so old links keep working; the [source map](source-map.md) lists every heading and entry.
- New decisions are recorded with the template ([decision records](../index.md)).

## As built

See [the decision records](../index.md) and [the template](../template.md).

## Related

- [ADR-0121](0121-move-documents-freely-and-lose-nothing.md).

Moved from the old decisions file: Decisions of 2026-12-13, item 6. The [source map](source-map.md) lists where every part of that file went.
