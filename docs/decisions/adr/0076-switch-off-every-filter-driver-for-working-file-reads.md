# ADR-0076: Switch off every filter driver when Git reads working files

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-07 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Security |
| Applies from | Iteration 3 |

This record switches off every filter driver a repository's configuration names before Git reads the working files, because Git would otherwise run them during a plain status read. Built in iteration 3 (package 2), awaiting the maintainer's review.

## Context

No program a repository names may run ([ADR-0070](0070-never-run-programs-a-repository-names.md)). Whether `git status` itself runs a repository's filters was marked TO VERIFY at the iteration 3 interview. The package found that it does: a file with a clean filter whose modification time changed but whose size did not (or a racily clean one) makes a plain `git status` and a plain `git diff` run the clean filter, twice. The 2.31.0 source shows the path (`ie_modified` in `read-cache.c` to `apply_filter` in `convert.c`), and the same path runs for `ls-files --modified` and inside each submodule. `apply_filter` runs nothing when the command is empty.

## Options considered

The record names no alternatives. The `GIT_CONFIG_COUNT` environment pairs were used because, unlike `-c`, they carry any driver name as it is.

## Decision

From the iteration 3 table, row "To verify, settled: filters" (2026-12-07):

> Settled by package 2: yes, `git status` and a working-tree diff run a repository's clean filter (and process filter) for a file whose stat data changed but whose size did not, or that is racily clean. Experiment on Git 2.54 and the 2.31 source (`ie_modified` → `ce_modified_check_fs` → `ce_compare_data` → `index_fd` → `convert_to_git` → `apply_filter`). Stopped by switching every driver off through `GIT_CONFIG_COUNT`; details in "PROPOSAL, in use: iteration 3 safe reads of the work tree and the stashes" below.

That section is now [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md). In short: before each run that reads working files, gitMedussa lists the filter drivers the config knows and sets, for each, `clean`, `smudge` and `process` to empty and `required` to `false`, through `GIT_CONFIG_COUNT` and its pairs; `core.useBuiltinFSMonitor` is set to `false`; `--ignore-submodules=dirty` stops Git from running `status` inside submodules.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- `GIT_CONFIG_COUNT` needs Git 2.31.0, which fixes the minimum Git version ([ADR-0089](0089-require-git-2-31-0.md)).
- A filtered file whose stat data changed but whose content did not would show as modified (Git LFS after a checkout, for example). gitMedussa leaves such an entry out when only the filter could tell and counts it (`WorkTreeStatus::filtered_unknown`); its diff is "not available". The count was accepted on 2026-12-08 ([ADR-0090](0090-accept-the-filtered-file-count-and-interface-deviations.md), item 30).
- Residual gap: the config is read once before each run; a driver added between that read and the run is not covered ([ADR-0080](0080-threat-model-for-reading-a-repository.md)).

## As built

The typed runs `Status`, `IgnoredFolders`, `IndexSizes` and `Untracked` carry the switch-off as fixed parts ([`crates/gitmedussa-core/src/git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs), [`crates/gitmedussa-core/src/work_tree`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/work_tree)). Full detail: [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md). See [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0070](0070-never-run-programs-a-repository-names.md), [ADR-0079](0079-allow-only-typed-git-runs.md), [ADR-0089](0089-require-git-2-31-0.md).

Moved from the old decisions file: PROPOSAL, in use: iteration 3 safe reads; Iteration 3 table, row "To verify, settled: filters". The [source map](source-map.md) lists where every part of that file went.
