# ADR-0008: Name every subagent's model and effort; Opus is the highest model

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The start of the project |

This record makes the model and reasoning effort of every subagent explicit and visible, and caps subagents at Opus.

## Context

The maintainer wants to see what each subagent runs on as well as what it is doing, both to control cost and because the repository shows how the work is done. A subagent that silently inherits the main session's model hides that information.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> - **Opus is the highest model for subagents.** Every subagent launch names its model explicitly (Haiku, Sonnet or Opus); none is left to inherit the main agent's model, and forks of the main agent are not used for work.
> - **Model and effort are always visible.** Every subagent launch also sets its reasoning effort explicitly, and its description starts with both, for example `[opus·high] Build the diff view`, so the maintainer can see what each subagent runs on as well as what it is doing.

The first bullet is in the first commit (2026-11-30); the second was added the same day (commit `f3de20a3`).

## Consequences

- Every end-of-iteration report carries a table of the subagents used, with model and effort ([roadmap](../../roadmap.md), "The end-of-iteration report").
- Forks of the main session are not used for work.

## As built

The rules are in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md); see [Roles and models](../../method/roles-and-models.md).

## Related

- [ADR-0006](0006-fit-each-subagent-to-its-task.md), [ADR-0012](0012-commits-name-the-model-that-made-them.md).

Moved from the old decisions file: `CLAUDE.md`, Models. The [source map](source-map.md) lists where every part of that file went.
