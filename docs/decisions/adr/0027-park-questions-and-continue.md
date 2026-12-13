# ADR-0027: Park open questions and continue

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Iteration 0 |

This record lets the main session keep working instead of stopping for a question, and collects every open question for the end of the iteration.

## Context

The roadmap says the main agent "works independently for long periods" ([How an iteration runs](../../project/iteration-process.md#how-an-iteration-runs), step 7). The reasoning is not recorded beyond the rule's text.

## Options considered

The record names no alternatives.

## Decision

> The main agent does not block on a question while other work can go on. It takes the conservative choice or leaves that piece, lists every open question and assumption in the end-of-iteration report, and stops only for something risky or irreversible, or when nothing else can move.

## Consequences

- Many records of this collection are working choices taken under this rule and still awaiting the maintainer; their status says so (for example [ADR-0035](0035-split-the-code-into-a-core-and-an-application-crate.md) to [ADR-0038](0038-abort-on-panic-in-release-builds.md) and [ADR-0053](0053-use-gix-imara-diff.md) to [ADR-0062](0062-use-the-native-menu-bar-on-macos-only.md)).
- The end-of-iteration reports and the [open points and proposals](../../project/open-points.md) list what was parked.

## As built

See [Working rules](../../method/rules.md).

## Related

- [ADR-0003](0003-interview-the-maintainer-first.md), [ADR-0025](0025-run-each-iteration-on-its-own-branch.md).

Moved from the old decisions file: Decided table, row "Park and continue". The [source map](source-map.md) lists where every part of that file went.
