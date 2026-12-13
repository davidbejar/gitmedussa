# ADR-0086: Accept the Git time-out texts and offer the rows loaded after a failure

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 fixes |

This record accepts the texts and behaviour of the Git silence questions and adds a way to see the rows already loaded when a history load stops or fails.

## Context

The silence rules ([ADR-0068](0068-ask-the-user-after-30-seconds-of-git-silence.md), [ADR-0069](0069-stop-a-silent-refresh-after-45-seconds.md)) needed texts, and a stopped or failed history load had only a full error page, which hid the rows that had loaded. These are answers of the interview of 2026-12-08.

## Options considered

For item 26: a second button on the error page (taken) or an error bar above the rows. No other alternatives are recorded.

## Decision

**Git time-out**

- **25.** Texts accepted as written: "Git is not answering. Keep waiting or stop?" with "Keep waiting"
    and "Stop"; "Git did not answer. Refresh stopped."; "Git did not answer, so the changed files
    were not read. Select the commit again to try once more."; "Git did not answer, so these
    changes may be out of date. They show as they were."
- **26.** A stopped or failed history load keeps the full error page. The page gains a second button
    next to "Retry", "Show the rows loaded" (working label), which switches to the partial graph;
    the partial graph carries a small "incomplete" note. (Chosen over an error bar above the
    rows.) Still a fixes package of iteration 3.
- **27.** A Git process that cannot be killed is given up after 30 s and stays a zombie until exit on
    macOS. Accepted; documented.
- **28.** Only a real Windows machine can show that Stop kills the real `git.exe`. Accepted.

On 2026-12-09 the maintainer answered "Keep Retry" for the error page's Retry button ([ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md)), and "Keep labels, one note at a time" for the labels "Show the rows loaded" and "History is incomplete." (item 10 of [ADR-0096](0096-answer-iteration-3s-open-questions.md)).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- Items 27 and 28 are known limits: on macOS an unkillable Git process stays a zombie until exit; only a real Windows machine can show that Stop kills the real `git.exe`, which is still untried.

## As built

[`crates/gitmedussa-core/src/git/silence.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs); see [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0068](0068-ask-the-user-after-30-seconds-of-git-silence.md), [ADR-0069](0069-stop-a-silent-refresh-after-45-seconds.md), [ADR-0096](0096-answer-iteration-3s-open-questions.md).

Moved from the old decisions file: Decisions of 2026-12-08, items 25 to 28. The [source map](source-map.md) lists where every part of that file went.
