# ADR-0003: Interview the maintainer before planning, and ask rather than assume

| | |
|---|---|
| Status | Accepted; amended by [ADR-0074](0074-interview-through-the-question-dialog.md) |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The start of the project |

This record makes the maintainer's interview the first step of any planned stretch of work, and makes asking the rule whenever a decision belongs to the maintainer.

## Context

The project is built by AI agents for one maintainer, who owns every decision. Agents left to fill gaps tend to assume. The repository is also meant as a showcase of how the maintainer does agentic coding, so the way decisions are reached matters as much as the code.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> - **Interview first.** Before planning an increment or starting a long stretch of work, interview the maintainer in as many rounds as needed and confirm every major decision (features, architecture, framework, security, testing, docs).
> - **Ask, do not assume.** When a request is unclear or a decision belongs to the maintainer, ask before acting.

The first version (2026-11-30) ended the interview rule with "Use the question dialog, several questions with options per round." The format was made exact on 2026-12-06 ([ADR-0074](0074-interview-through-the-question-dialog.md)).

## Consequences

- Every iteration starts with an interview, and the answers are recorded as decisions (for example [ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md) to [ADR-0104](0104-search-the-subject-the-author-and-the-hash.md) for iteration 4).
- Work slows when the maintainer is away; [ADR-0027](0027-park-questions-and-continue.md) (park and continue) is the counterweight during an iteration.

## As built

The rule is in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md). How it works in practice is in [Working rules](../../method/rules.md).

## Related

- Amended by [ADR-0074](0074-interview-through-the-question-dialog.md) (the question dialog and "only the maintainer answers").
- [ADR-0004](0004-explain-the-work-then-wait-for-a-go.md) (explain, then wait).

Moved from the old decisions file: `CLAUDE.md`, Working method. The [source map](source-map.md) lists where every part of that file went.
