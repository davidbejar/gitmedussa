# ADR-0004: Explain the work packages, then wait for an explicit go

| | |
|---|---|
| Status | Accepted; amended by [ADR-0025](0025-run-each-iteration-on-its-own-branch.md) |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The start of the project |

This record says that work starts only after the maintainer has heard what will be done and has given an explicit go.

## Context

The rule decides when agents may start work. Its first version spoke of increments, the current one of iterations. The reasoning is not recorded beyond the rule's own text, which warns: "A question about starting is not a go".

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md` today:

> - **Explain, then wait.** Before each iteration, explain its work packages: what each is for, how it will be built, and which model and effort its subagent gets. Then wait for questions. A question about starting is not a go: start only on an explicit go. One go covers one whole iteration as explained, and nothing beyond it.

The first version (2026-11-30) spoke of an "increment" and said "that go covers only the packages just listed". On 2026-12-03 it became one go per whole iteration, with the model and effort of each package named ([ADR-0025](0025-run-each-iteration-on-its-own-branch.md)).

## Consequences

- Each iteration has an explanation step before its go, recorded in the [iteration pages](../../project/iterations/index.md).
- Anything outside the iteration as explained needs a new go, which is why fix rounds and extra packages are explained and approved separately (for example the fix round after iteration 3, [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md)).

## As built

The rule is in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md); the iteration steps are in [How an iteration runs](../../project/iteration-process.md#how-an-iteration-runs).

## Related

- Amended by [ADR-0025](0025-run-each-iteration-on-its-own-branch.md) (one go covers one whole iteration).
- [ADR-0003](0003-interview-the-maintainer-first.md), [ADR-0007](0007-only-the-maintainer-merges-tags-and-publishes.md).

Source: `CLAUDE.md`, Working method. This decision was not in the old decisions file; it is taken from `CLAUDE.md`, which still holds it.
