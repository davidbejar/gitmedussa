# ADR-0026: Review every piece of work independently before it is merged

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Iteration 0 |

This record requires a second subagent, which did not write the work, to review every piece of work before it is merged into the iteration branch.

## Context

Most work is written by subagents ([ADR-0005](0005-the-main-session-orchestrates-subagents-make-changes.md)). The reasoning for a second reviewer is not recorded beyond the rule's text; the stricter rule for sensitive code is [ADR-0006](0006-fit-each-subagent-to-its-task.md).

## Options considered

The record names no alternatives.

## Decision

> Every piece of work is reviewed by a second subagent that did not write it before it is merged into the iteration branch. Sensitive code keeps the stricter rule: Opus writes it, a separate reviewer checks it.

## Consequences

- Each work package in the roadmap names an author and a separate reviewer, with model and effort.
- Several decisions record findings that came from review, for example the `--no-ignore-revs-file` option of blame ([Blame in the core](../../architecture/notes/blame-core.md)).

## As built

See [Reviews](../../method/reviews.md).

## Related

- [ADR-0006](0006-fit-each-subagent-to-its-task.md), [ADR-0025](0025-run-each-iteration-on-its-own-branch.md).

Moved from the old decisions file: Decided table, row "Independent review". The [source map](source-map.md) lists where every part of that file went.
