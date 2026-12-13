# ADR-0018: Screen-reader support is not a goal

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | The start of the project |

This record states that screen-reader support is not a goal of the application.

## Context

Accessibility support differs widely between UI toolkits. The stack research found GPUI invisible to Narrator in an April 2025 survey (AccessKit work came later and was not re-tested), Slint the only natively drawn Rust toolkit that passed Narrator cleanly, and it listed "what level of accessibility is required" among the maintainer's questions ([stack research](../../research/desktop-git-client-stack-options.md)). The answer shapes which toolkits remain open.

## Options considered

The record names no alternatives. The research raised the level of accessibility as an open question without proposing levels.

## Decision

> Screen-reader support is not a goal of the application.

## Consequences

- The toolkit choice could weigh speed and look over screen-reader support ([ADR-0022](0022-use-gpui-for-the-interface.md)).
- The application is not tested with VoiceOver or Narrator.

## As built

Nothing is built for screen readers.

## Related

- [ADR-0022](0022-use-gpui-for-the-interface.md).

Moved from the old decisions file: Decided table, row "Accessibility". The [source map](source-map.md) lists where every part of that file went.
