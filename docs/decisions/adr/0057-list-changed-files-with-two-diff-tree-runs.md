# ADR-0057: List a commit's changed files with two concurrent `git diff-tree` runs

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Performance |
| Applies from | Iteration 2 |

This record lists a commit's changed files with two concurrent `git diff-tree` runs: one for the list and one for the line counts. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

The roadmap had assumed one short `git` run per selected commit, because the long-lived reader form has no end-of-reply mark for this output. One run that lists the files and counts lines is slow on commits with many files.

## Options considered

- **Two concurrent runs** (taken).
- **One run per commit**, as the roadmap assumed.

## Decision

From the old "Open" list:

> PROPOSAL: the changed-file list uses one short `git` run per selected commit, because the long-lived form has no end-of-reply mark. See the [roadmap](../../roadmap.md), iteration 2 assumptions. *As built:* two concurrent `git diff-tree` runs per commit, one for the list and one for the counts.

From the iteration 2 table, row "Changed-file list":

> Two concurrent `git diff-tree` runs per commit, for the list and for the counts. A 3-file commit: list 12.7 ms, counts 13.5 ms, against 12.7 ms for one run. 20,000 files: list about 31 ms against about 800 ms.

## Consequences

- The list shows quickly even for a commit with 20,000 files; the counts follow.
- Two processes start per selected commit.

## As built

The two `diff-tree` typed runs are in [`crates/gitmedussa-core/src/git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs); see [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0047](0047-compare-a-merge-commit-with-its-first-parent.md).

Moved from the old decisions file: Open list (changed-file list); PROPOSAL table, row "Changed-file list". The [source map](source-map.md) lists where every part of that file went.
