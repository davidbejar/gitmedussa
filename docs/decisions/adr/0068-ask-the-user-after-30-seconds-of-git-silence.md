# ADR-0068: Ask the user after 30 seconds of Git silence; stop nothing the user started without a click

| Field | Value |
|---|---|
| Status | Accepted (amended 2026-12-08) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record decides what happens when Git stops answering during a command the user started: after 30 seconds without output the user is asked, and nothing is stopped without the user's click.

## Context

A `git` run can stop producing output. Before iteration 3 a hung `git --version` or `git rev-parse` in the open step could not be cancelled by the program (iteration 2 open points). The amendment of 2026-12-08 adds that a large history load is not cut off while rows keep arriving.

## Options considered

The first proposal was a time-out; on 2026-12-08 the maintainer made the rule depend on silence, not on total time. No other alternatives are recorded.

## Decision

From the iteration 3 table, row "Git time-out, user's command":

> After 30 seconds without output the user is asked "Git is not answering. Keep waiting or stop?"; nothing is stopped without the user's click. Decided 2026-12-08: loading a large history is not cut off while rows keep arriving; only 30 seconds without any output asks the question.

## Consequences

- Every run, one-shot, streamed or on a long-lived reader, has a silence watchdog.
- The texts were accepted on 2026-12-08 ([ADR-0086](0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md)); two questions in a row in a hanging reftable repository were accepted on 2026-12-09 ([ADR-0096](0096-answer-iteration-3s-open-questions.md), item 14).

## As built

The watchdog is [`crates/gitmedussa-core/src/git/silence.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs). From the old file, on iteration 2's open points: "A hung `git --version` or `git rev-parse` in the open step cannot be cancelled by the program, but since iteration 3 it is stopped like every other run: one-shot, streamed or on a long-lived reader, a run has a silence watchdog (the user is asked after 30 seconds without output, a refresh is stopped after 45; see `git/silence.rs`)." (in full in [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md)). See [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0069](0069-stop-a-silent-refresh-after-45-seconds.md) (the automatic refresh), [ADR-0086](0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md).

Moved from the old decisions file: Iteration 3 table, row "Git time-out, user's command". The [source map](source-map.md) lists where every part of that file went.
