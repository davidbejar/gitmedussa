# ADR-0094: Close iteration 3: run the benchmark that night, accept the idle-memory risk, add a fix round

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-09 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Iteration 3 |

This record collects the maintainer's answers when iteration 3 was closed on 2026-12-09: the idle-memory risk is accepted, the benchmark runs that night, a fix round follows the iteration, and several smaller points.

## Context

Iteration 3 ended with open points: the memory investigation, the third drawing buffer, the benchmark timing, an idle memory reading close to the 100 MB gate, a stray file in four commits that Windows cannot check out, and a benchmark run that stopped on its own privacy check. Each answer below is the maintainer's in the question dialog. What stands under "decided" is the maintainer's answer; anything else is labelled.

## Options considered

The answers quote the chosen options; the alternatives offered are not recorded except where the text names them.

## Decision

**Other answers of the same day.**

- Memory of the history load that a refresh compares: "Reduce at source, no zone". This is the
  decision already recorded above, and package H built it.
- The third drawing buffer (a third window drawing buffer of about 16 MB was seen in the memory
  investigation; what triggers it is not established): first "Investigate now" (package I), then,
  because the investigation could not finish, "Move it out of iteration 3". Package I is owed;
  it was later given to iteration 4 (see below). Update 2026-12-10: moved to iteration 5.
- The Retry button on the error page: "Keep Retry".
- The close-out: "Prepare now, bench later". The recorded measurements of package 14b: "Later
  today, with the benchmark".

**Answers of the same day, after the close-out (benchmark and follow-ups).** Each is the
maintainer's answer in the question dialog, in the words given:

- Timing of the benchmark and of 14b: "We do this later tonight", then "go, run the benchmarks
  now".
- The idle memory gate risk (98.3 to 102.9 MB after refreshes in the memory investigation, against
  the 100 MB gate; the official run read 79.8 to 80.5 MB): "I am currently ok with this, let's see
  if this becomes a problem later."
- Package I, the investigation of the third window drawing buffer: "Iteration 4." It needs its own
  explanation and go there. This replaces "no new home assigned". Update 2026-12-10: moved to
  iteration 5 ("Postpone it to iteration 5", see the decisions of iteration 4 below).
- The four commits of package C's branch that hold a stray file Windows cannot check out: "Merge as
  usual". A known oddity of the history, nothing rewritten.
- Follow-ups from the open questions: "A fix round after iteration 3". It needs its own
  explanation and go, together with the findings from trying the product by hand on Windows.
- Question rounds on the open questions: "After the benchmark tonight".
- Trying the product on a real Windows machine: "will try after we merge iteration 3, we may add a
  bug fixing round before iteration 4."
- Exit code 12 of the benchmark script (its personal-data check matched the machine's short host
  name inside the recorded hardware model identifier; no personal data was in the files): "Keep
  run, fix check after". The check was then fixed (working record, see the roadmap outcome).

**Leftover test processes.** The maintainer approved stopping three test processes left over
from 2026-12-07 (stash listing runs blocked on a pipe, from an early version of a test). They were
stopped. The test now cleans up after itself (package F's `Unblock` guard).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- The fix round after iteration 3 (0.3.1) was explained and run on 2026-12-10.
- The third drawing buffer moved on; see [ADR-0099](0099-postpone-the-third-window-drawable.md).
- The four commits with the stray file stay in the history as they are.

## As built

The outcomes are in [Iteration 3](../../project/iterations/iteration-3.md#iteration-3-outcome).

## Related

- [ADR-0093](0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md), [ADR-0095](0095-run-the-macos-ci-locally.md), [ADR-0096](0096-answer-iteration-3s-open-questions.md), [ADR-0099](0099-postpone-the-third-window-drawable.md).

Moved from the old decisions file: Decisions of 2026-12-09 (close-out), other answers and follow-ups. The [source map](source-map.md) lists where every part of that file went.
