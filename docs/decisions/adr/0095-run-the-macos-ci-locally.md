# ADR-0095: Run the macOS CI locally with a script in the repository

| Field | Value |
|---|---|
| Status | Accepted (form settled 2026-12-10; parts are working choices, marked in the Decision) |
| Date | 2026-12-09 |
| Decided by | The maintainer |
| Area | Testing |
| Applies from | Iteration 4 |

This record runs the macOS CI steps on the maintainer's Mac with a script in the repository, because GitHub's macOS runners were not available, and keeps GitHub for the Windows jobs.

## Context

On 2026-12-09 GitHub gave the macOS arm64 jobs no runner for hours, while the Windows jobs were green. The rule was CI green on three platforms before a merge.

## Options considered

- **A script in the repository** (taken on 2026-12-10).
- **A self-hosted runner** (not taken).

## Decision

**A local macOS CI (2026-12-09).** From about 15:10 UTC GitHub gave the macOS arm64 jobs no runner;
each was cancelled after 15 minutes in the queue with no step run. Windows x64 and Windows ARM64
were green. The maintainer's words: "could we setup a local ci to run the mac CI? if so we can put
it in the code, build it and test it for iteration 4, so we only rely on github for windows, and
then for now we assume mac ci working since windows does work. my assumption is that mac resources
are expensive and in high demand hence github  rations their availability". Decided: a local macOS
CI is owed to iteration 4 and needs that iteration's explanation and go; whether it is a script in
the repository or a self-hosted runner is not decided. Update 2026-12-10: a script in the
repository, to be built in iteration 4 (package 2), not a self-hosted runner. Working choice of
the main agent, not part of the decision: for now, the merge of 14b (`8a24442`) and of the document update went in on green
Windows CI plus the full local checks on macOS on the merge result (fmt, clippy, 2,538 Rust tests
passed with 17 ignored, 259 Python tests, the orphans check). The rule "CI green on three platforms
before a merge" was not met for macOS for these two merges.

From the decisions of 2026-12-10, "Also in iteration 4":

**Also in iteration 4.** A local macOS CI as a script in the repository (not a self-hosted
runner): the same steps as CI (format check, clippy, tests, smoke test), run by subagents before a
merge. The flaky tests are investigated and fixed.

## Consequences

- Subagents run the macOS checks locally before a merge; GitHub runs Windows x64 and ARM64.
- For two merges of 2026-12-09 the three-platform rule was not met for macOS; the full local checks stood in.

## As built

[`tools/ci-local.sh`](https://github.com/davidbejar/gitmedussa/blob/main/tools/ci-local.sh); see [Local CI on the Mac](../../development/local-ci.md).

## Related

- [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md).

Moved from the old decisions file: Decisions of 2026-12-09 (close-out), "A local macOS CI"; Decisions of 2026-12-10, "Also in iteration 4". The [source map](source-map.md) lists where every part of that file went.
