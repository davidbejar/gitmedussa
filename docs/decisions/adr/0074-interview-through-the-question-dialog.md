# ADR-0074: Interview through the question dialog; only the maintainer answers

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Iteration 3 |

This record fixes the format of the maintainer's interview, a question dialog with at most four questions a round, and reserves every answer for the maintainer.

## Context

The interview rule ([ADR-0003](0003-interview-the-maintainer-first.md)) said to use the question dialog with "several questions with options per round". In practice agents could slip from asking into deciding: an advisor or a subagent proposing an answer, or a recommendation presented as settled. The maintainer made the format and the ownership of answers explicit on 2026-12-06 (commit `530472eb`).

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

Moved from the old decisions file: `CLAUDE.md`, Working method. The [source map](source-map.md) lists where every part of that file went.
