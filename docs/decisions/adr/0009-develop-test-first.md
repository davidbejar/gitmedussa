# ADR-0009: Develop test-first

| Field | Value |
|---|---|
| Status | Amended by [ADR-0021](0021-allow-untested-interface-code-in-probes-only.md) and [ADR-0043](0043-allow-untested-code-the-test-platform-cannot-observe.md) |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Testing |
| Applies from | The start of the project |

This record makes test-driven development the way every behaviour change is written.

## Context

Most code in the project is written by subagents and reviewed by other subagents ([ADR-0005](0005-the-main-session-orchestrates-subagents-make-changes.md), [ADR-0026](0026-review-every-piece-of-work-independently.md)). The rule is in the first commit of the repository. The reasoning is not recorded beyond the rule's text.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> - **Test-driven development.** Every behaviour change starts with a failing test, then the smallest change that makes it pass, then a refactor with the tests green. No production code without a test that needed it.

## Consequences

- The ability to write a failing interface test first was one of the things the toolkit probes had to show ([ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md), [ADR-0021](0021-allow-untested-interface-code-in-probes-only.md)).
- Code that the test platform cannot observe needed a standing exception ([ADR-0043](0043-allow-untested-code-the-test-platform-cannot-observe.md)); any other exception needs the maintainer's approval beforehand.
- Each iteration report lists test-first slips; for example the slips of iteration 2 were put to the maintainer ([open points](../../project/open-points.md)).

## As built

How the tests are organised and run is in [Testing](../../development/testing.md).

## Related

- Amended by [ADR-0021](0021-allow-untested-interface-code-in-probes-only.md) (probes) and [ADR-0043](0043-allow-untested-code-the-test-platform-cannot-observe.md) (code the test platform cannot observe).

Source: `CLAUDE.md`, Methodology. This decision was not in the old decisions file; it is taken from `CLAUDE.md`, which still holds it.
