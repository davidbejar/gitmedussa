# ADR-0011: Never commit to main; every change reaches it through a pull request

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The start of the project |

This record forbids any commit on main: every change, documentation included, reaches main through a pull request that the maintainer merges.

## Context

Main is the branch the maintainer merges into ([ADR-0007](0007-only-the-maintainer-merges-tags-and-publishes.md)). The rule was added on the first day, together with the GitKraken research report (commit `198ea8f6`). The reasoning is not recorded beyond the rule's text.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md` today:

> - **Never commit to main.** Every change, documentation included, is made on a branch and reaches main only through a pull request that the maintainer merges. Merging reviewed work into an iteration branch is the only merge Claude performs.

The first version ended with "This is the only way to work here."; the sentence about iteration branches replaced it on 2026-12-03 ([ADR-0025](0025-run-each-iteration-on-its-own-branch.md)).

## Consequences

- Work happens on iteration branches and on small branches under them ([ADR-0025](0025-run-each-iteration-on-its-own-branch.md)).
- Even this documentation push reaches main through one pull request.

## As built

The rule is in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md); see [Working rules](../../method/rules.md).

## Related

- [ADR-0007](0007-only-the-maintainer-merges-tags-and-publishes.md), [ADR-0025](0025-run-each-iteration-on-its-own-branch.md).

Source: `CLAUDE.md`, Working method. This decision was not in the old decisions file; it is taken from `CLAUDE.md`, which still holds it.
