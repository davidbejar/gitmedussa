# ADR-0070: Never run programs that a repository's configuration names

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Security |
| Applies from | Iteration 3 |

This record forbids running any program that a repository's configuration names, such as a clean filter or Git LFS, and makes the code that ensures it sensitive code.

## Context

The proposed threat model ([ADR-0080](0080-threat-model-for-reading-a-repository.md)) says that opening and refreshing a repository someone else made (cloned, downloaded, unpacked) must not "run any program its config, attributes or hooks name (filters, textconv, external diff, fsmonitor, hooks, pager, signature programs)". Iteration 3 brought reads of the working files (status, diffs of uncommitted changes), where Git might run such programs. Two facts were unknown at the interview and marked TO VERIFY.

## Options considered

The record names no alternatives.

## Decision

From the iteration 3 table:

> **Repository-configured programs.** Programs named by the repository's configuration (clean filters, Git LFS for example) are never run. Sensitive code: Opus writes it, tests first, and a second Opus reviews it.

> **To verify.** TO VERIFY, settled by the first Opus package and reported: whether `git status` itself runs a repository's filters for some files; how older stashes are listed safely, since the safe command builder refuses `stash` and `reflog` today.

Both were settled on 2026-12-07: [ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md) (filters) and [ADR-0077](0077-read-stashes-with-a-typed-log-run.md) (stashes).

## Consequences

- Filtered files (Git LFS, for example) cannot always be judged; a same-size change is counted and shown as a count (item 30 of 2026-12-08, [ADR-0090](0090-accept-the-filtered-file-count-and-interface-deviations.md)).
- The rule is the core of the threat model ([ADR-0080](0080-threat-model-for-reading-a-repository.md)).

## As built

See [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md) and [The Git process](../../architecture/git-process.md).

## Later: Open file and Show in Finder (2027-01-01)

"Open file" and "Show in Finder" ([DES-0147](../design/0147-open-file-and-show-in-finder-in-milestone-1.md)) are decided for version 0.7.0. Before "Open file" opens a file that may run (a fixed list per system, plus the executable bit), a dialog names the file and asks for confirmation each time, with Cancel as its default button ([DES-0167](../design/0167-ask-before-opening-a-file-that-may-run.md)). Nothing of this is built; what the code does is described here when it is. The rule of this record, that no program named by a repository's configuration is run, is not changed.

## Related

- [ADR-0045](0045-never-run-external-diff-programs-or-textconv.md), [ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md), [ADR-0077](0077-read-stashes-with-a-typed-log-run.md), [ADR-0079](0079-allow-only-typed-git-runs.md), [ADR-0080](0080-threat-model-for-reading-a-repository.md).

Moved from the old decisions file: Iteration 3 table, rows "Repository-configured programs" and "To verify". The [source map](source-map.md) lists where every part of that file went.
