# ADR-0006: Fit each subagent's model and effort to its task; Opus writes sensitive code

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The start of the project |

This record says how a subagent's model and reasoning effort are chosen, and puts sensitive code in the hands of the strongest model with tests first and an independent review.

## Context

Subagents can run on different models (Haiku, Sonnet, Opus) at different reasoning efforts. The rule matches them to the task and names the kinds of code it treats as sensitive. The reasoning is not recorded beyond the rule's text.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> - **Fit the subagent to the task.** Choose each subagent's model and reasoning effort from the complexity and length of its task: a small model at low effort for mechanical changes, Opus for sensitive code (credentials, SSH keys, tokens, and destructive Git operations such as hard reset, force push and discard), written tests first and reviewed by a second, independent subagent.

## Consequences

- Each iteration's explanation names a model and effort per package ([ADR-0004](0004-explain-the-work-then-wait-for-a-go.md)).
- Security-sensitive reading code was written by Opus with a second Opus reviewing it, for example the handling of repository-configured programs ([ADR-0070](0070-never-run-programs-a-repository-names.md)).
- Milestone 2 (push and pull, credentials) and milestone 3 (reset, discard, force push) fall under the stricter rule ([roadmap, Milestones 2 to 4](../../project/roadmap.md#milestones-2-to-4)).

## As built

The rule is in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md); how models are assigned is in [Roles and models](../../method/roles-and-models.md).

## Related

- [ADR-0008](0008-name-every-subagents-model-and-effort.md) (the model is always named), [ADR-0026](0026-review-every-piece-of-work-independently.md) (independent review).

Source: `CLAUDE.md`, Working method. This decision was not in the old decisions file; it is taken from `CLAUDE.md`, which still holds it.
