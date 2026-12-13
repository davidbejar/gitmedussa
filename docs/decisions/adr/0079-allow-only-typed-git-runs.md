# ADR-0079: Allow only typed Git runs built from fixed templates

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use, part of the threat model, [ADR-0080](0080-threat-model-for-reading-a-repository.md)) |
| Date | 2026-12-07 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Security |
| Applies from | Iteration 3 |

This record allows the Git engine to start only a closed set of typed runs, each built from a fixed template, so that no caller can express any other Git command line. Built in iteration 3 (package 2b); part of the proposed threat model.

## Context

Before package 2b the engine had an allow-list of subcommands with checks on options. The threat model's tests arm a repository with hostile data, such as a branch `--output=x`, a `pretty.evil` alias and a stash message of format directives. The decision gives its reason: what it lists "can no longer be expressed at all".

## Options considered

- **An allow-list of subcommands with option checks** (the earlier form, replaced).
- **Typed runs** (taken): "the engine can start only the command lines of its own fixed templates".

## Decision

From the threat model, "Typed runs (package 2b)":

> Nobody outside the Git engine can express a Git run. The engine (`crates/gitmedussa-core/src/git/run.rs`) holds a closed set of typed runs, one per run the product makes

and, from the safe reads section:

> Package 2b replaced the allow-list and its option checks with typed runs (see "Typed runs" in the threat model below): the engine can start only the command lines of its own fixed templates, so `diff`, `difftool`, `grep`, `hash-object`, `stash`, `reflog`, any other subcommand, any option such as `--output`, `--remerge-diff`, `-v` on `status` or `--edit` on `config`, and any format or variable a caller would add can no longer be expressed at all.

The full list of runs, what a caller may pass, the guarantees for every run and the tests that pin them are in [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- A new Git run is a code change in the engine, with a pinned row in the table test; it does not compile until the test has an arm for it.
- A source scan pins the engine's command file as the only product code that starts a process.
- Later runs (blame, file history) were added as typed runs with their own pinned options ([ADR-0108](0108-read-a-files-history-with-git-log-follow.md), [ADR-0109](0109-stream-blame-with-git-blame-incremental.md)).

## As built

[`crates/gitmedussa-core/src/git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs), the pinning table [`crates/gitmedussa-core/src/git/run/pinning.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/pinning.rs) and the hostile-repository test [`crates/gitmedussa-core/src/git/run/hostile.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/hostile.rs). See [The Git process](../../architecture/git-process.md) and [Threat model](../../security/threat-model.md).

## Related

- Part of [ADR-0080](0080-threat-model-for-reading-a-repository.md); [ADR-0045](0045-never-run-external-diff-programs-or-textconv.md), [ADR-0070](0070-never-run-programs-a-repository-names.md), [ADR-0088](0088-strip-git-variables-from-gits-environment.md).

Moved from the old decisions file: PROPOSAL, for the maintainer: threat model, "Typed runs (package 2b)". The [source map](source-map.md) lists where every part of that file went.
