# ADR-0043: Allow untested code only where GPUI's test platform cannot observe it

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Testing |
| Applies from | Iteration 1 |

This record approves one standing exception to test-first: code that GPUI's test platform cannot observe.

## Context

Test-driven development is the rule ([ADR-0009](0009-develop-test-first.md)). GPUI's test platform runs views headless, so some code has no observable effect there: pixels actually painted, the real window's size and place, the program's entry point and quitting. Writing a failing test first for those is not possible.

## Options considered

The record names no alternatives.

## Decision

> Code that GPUI's test platform cannot observe (pixel painting, window size and placement, the program entry point, quit behaviour) may be written without a test. Everything else stays test-first, and each end-of-iteration report lists exactly which code used this exception. This is a standing exception to test-driven development, approved by the maintainer; it is also in `CLAUDE.md`.

`CLAUDE.md` calls it the "Approved standing exception for code the test platform cannot observe (2026-12-04)".

## Consequences

- Each iteration report lists the code that used the exception.
- Some effects are pinned anyway by reading painted quads back on the test platform, for example the colours of the file menu's target mark.

## As built

See [Testing](../../development/testing.md).

## Related

- Amends [ADR-0009](0009-develop-test-first.md); [ADR-0021](0021-allow-untested-interface-code-in-probes-only.md).

Moved from the old decisions file: Decided table, row "Test-first exception". Also stated in `CLAUDE.md`, Methodology, which still holds it. The [source map](source-map.md) lists where every part of the old file went.
