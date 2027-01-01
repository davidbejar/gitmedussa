# ADR-0080: Defend the user against a repository someone else made (threat model)

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal until the security pass, [ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)) |
| Date | 2026-12-07 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Security |
| Applies from | Iteration 3 |

This record is the proposed threat model for reading a repository: what gitMedussa defends against when it opens a repository someone else made, and what it does not. It stays a proposal until the security pass at the end of milestone 1.

## Context

Git reads a repository's configuration, attributes and hooks, and some of them name programs that Git runs. The model below lists what gitMedussa defends when it opens and refreshes a repository someone else made (cloned, downloaded, unpacked). Iteration 3 (package 2) proposed this model. On 2026-12-08 the maintainer did not accept the residual cases as decided; the environment rule inside it was decided separately ([ADR-0088](0088-strip-git-variables-from-gits-environment.md)).

## Options considered

The record names no alternatives.

## Decision

Proposed, not decided:

Proposed in iteration 3 (package 2). Not yet confirmed. The maintainer did not accept the residual
cases as decided on 2026-12-08: it stays a proposal until the security pass in the code review and
documentation iteration at the end of milestone 1, where it is decided. The environment rule inside
it is decided (see below).

**Defended.** Opening and refreshing a repository someone else made (cloned, downloaded,
unpacked) must not:

- run any program its config, attributes or hooks name (filters, textconv, external diff,
  fsmonitor, hooks, pager, signature programs), nor one named by a submodule's config;
- write to it (no index refresh, no lock files, no reflog);
- read, through gitMedussa's own reads, files outside the opened work tree (a `core.worktree`
  elsewhere, a symlink or junction in the work tree). Git itself still reads the files the
  config names (`include.path`, `core.attributesFile`, `core.excludesFile`,
  `objects/info/alternates`), and the object reader can show objects found through alternates;
  none of these runs a program;
- use the network (no lazy fetch in a partial clone, no transport).

**Not defended.** Someone who can write to the repository or the work tree while gitMedussa reads
it:

- the config race: a filter driver added between the config read and the `git` run;
- the swap of a folder in the middle of a path for a symlink (macOS) or a junction (Windows)
  between the check of each folder and the open of the file. The last part of the path is opened
  without following a link on both systems; the folders before it are only checked.

**Residual case.** A folder above the opened one is still read when the repository's
`core.worktree` names it and that folder holds its own `.git` (a file, or a symlink) naming this
git dir: it then claims the repository as its work tree, as a linked worktree or a separate git
dir does.

The typed runs (package 2b), what the engine guarantees for every run, what it does not guarantee and the known reftable gap are in [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- The defended list is what the code enforces today ([ADR-0045](0045-never-run-external-diff-programs-or-textconv.md), [ADR-0070](0070-never-run-programs-a-repository-names.md), [ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md), [ADR-0078](0078-read-only-a-work-tree-that-belongs-to-the-repository.md), [ADR-0079](0079-allow-only-typed-git-runs.md), [ADR-0088](0088-strip-git-variables-from-gits-environment.md)).
- A crafted stash record line can show a commit no branch reaches: it shows more, never hides (item 14 of 2026-12-08, [ADR-0083](0083-accept-iteration-3s-stash-behaviour.md)).
- The model is decided at the security pass ([ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)).

## As built

See [Threat model](../../security/threat-model.md) and [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md).

## Later: Open file and Show in Finder (2027-01-01)

"Open file" and "Show in Finder" ([DES-0147](../design/0147-open-file-and-show-in-finder-in-milestone-1.md)) are decided for version 0.7.0. Before "Open file" opens a file that may run (a fixed list per system, plus the executable bit), a dialog names the file and asks for confirmation each time, with Cancel as its default button ([DES-0167](../design/0167-ask-before-opening-a-file-that-may-run.md)). Nothing of this is built; what the code does is described here when it is. This record stays a proposal until the security pass.

## Related

- [ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md), [ADR-0079](0079-allow-only-typed-git-runs.md), [ADR-0088](0088-strip-git-variables-from-gits-environment.md).

Moved from the old decisions file: PROPOSAL, for the maintainer: threat model for reading a repository. The [source map](source-map.md) lists where every part of that file went.
