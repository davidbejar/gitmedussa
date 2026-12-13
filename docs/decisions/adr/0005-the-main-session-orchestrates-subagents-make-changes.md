# ADR-0005: The main session orchestrates; subagents make every change

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The start of the project |

This record splits the work between the main session, which plans and reviews, and subagents, which make every change.

## Context

One long-running session that both plans and edits loses track of the plan and mixes roles. The project wanted a clear separation: one session that talks to the maintainer and keeps the overview, and many short-lived workers that each do one job with a model fitted to it ([ADR-0006](0006-fit-each-subagent-to-its-task.md)).

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> - **The main agent orchestrates, subagents do the work.** The main agent plans, briefs, reviews and reports, and may read the repository and the pull request state to do so. Every change is made by subagents, small jobs included, launched in parallel when the work is independent.

and, under Models:

> - **Fable is the project advisor.** It runs the main session: it interviews, plans, briefs, reviews and reports. It does not implement.

## Consequences

- Even a one-line change is a subagent job with its own brief, which costs some overhead per change.
- Work that does not depend on other work runs in parallel, which needs isolated checkouts ([ADR-0034](0034-work-in-parallel-in-separate-worktrees.md)).
- Every change has an author that is not the reviewer, which the independent review rule builds on ([ADR-0026](0026-review-every-piece-of-work-independently.md)).

## As built

The rules are in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md). The roles are described in [Roles and models](../../method/roles-and-models.md).

## Related

- [ADR-0006](0006-fit-each-subagent-to-its-task.md), [ADR-0008](0008-name-every-subagents-model-and-effort.md), [ADR-0026](0026-review-every-piece-of-work-independently.md).

Moved from the old decisions file: `CLAUDE.md`, Working method and Models. The [source map](source-map.md) lists where every part of that file went.
