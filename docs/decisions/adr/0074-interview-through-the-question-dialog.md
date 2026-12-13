# ADR-0074: Interview through the question dialog; only the maintainer answers

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Iteration 3 |

This record fixes the format of the maintainer's interview, a question dialog with at most four questions a round, and reserves every answer for the maintainer.

## Context

The interview rule ([ADR-0003](0003-interview-the-maintainer-first.md)) said to use the question dialog with "several questions with options per round". On 2026-12-06 (commit `530472eb`) the maintainer made the format exact and said who answers. The reasoning is not recorded beyond the rule's text.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> - **The interview uses the question dialog.** Each round asks up to four questions through the question dialog. Every question gives the recommended option first, marked as recommended, then the other realistic options, and always allows a free-text answer. Rounds continue until nothing is left unclear or assumed. No skill or shorthand request (for example "grill me") changes this format.
> - **Only the maintainer answers.** A decision put to the maintainer stays open until the maintainer answers it. The main agent, subagents and the advisor tool may look up facts and prepare the questions; they never answer a question for the maintainer, and their output is never presented as a decision.

## Consequences

- Decisions in this collection quote the maintainer's chosen option, often with "(Recommended)" when the recommended option was chosen.
- Working choices that were not put to the maintainer stay open, and their records say so.

## As built

The rules are in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md); see [Working rules](../../method/rules.md).

## Related

- Amends [ADR-0003](0003-interview-the-maintainer-first.md).

Source: `CLAUDE.md`, Working method. This decision was not in the old decisions file; it is taken from `CLAUDE.md`, which still holds it.
