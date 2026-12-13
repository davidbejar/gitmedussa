# ADR-0083: Accept the 250 ms stash wait and the known issues of reading and drawing stashes

| Field | Value |
|---|---|
| Status | Amended by [ADR-0092](0092-find-stashes-in-reftable-repositories.md) (item 11) |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record accepts how iteration 3 shows stashes, and lists the stash cases that are known issues.

## Context

Stashes are read without `git stash` or `git reflog` ([ADR-0077](0077-read-stashes-with-a-typed-log-run.md)) and drawn in the graph with their helper commits hidden. The packages reported edge cases where that drawing or reading goes wrong. These are answers of the interview of 2026-12-08.

## Options considered

The record names no alternatives. On item 12, research found no source for how GitKraken or other clients draw the case.

## Decision

**Stashes**

- **10.** The 250 ms stash wait and its behaviour when exceeded (stashes drawn as ordinary commits for
    that load, history compared again until resolved). Accepted.
- **11.** Repositories in the reftable format show no stashes: accepted for now; fixes package.
- **12.** A branch or tag pointing at a stash's own commit draws that stash as an ordinary commit with
    its helper commits visible. Known issue. (Research found no source for how GitKraken or other
    clients draw this case.)
- **13.** An unusual stash record (a link, a FIFO, oversize, malformed) shows no stash rows. Known
    issue; to consider in a fixes package.
- **14.** A hand-edited or crafted stash record line can show a commit no branch reaches. It shows more,
    never hides, and Git's own stash list would list it. Accepted and documented (threat model
    residual).
- **15.** Stash details are capped at 1,000 files. Accepted.

## Consequences

- Item 11 (reftable) and item 13 (unusual records) were designed on 2026-12-09 ([ADR-0092](0092-find-stashes-in-reftable-repositories.md)): Git's own line rule is followed, so what Git skips is skipped and the rest kept.
- Items 12 and 14 go into the list of known issues of the documentation iteration ([ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)).

## As built

See [How stashes are found](../../architecture/notes/stashes.md) and [Loading the history](../../architecture/loading-history.md).

## Related

- Item 11 amended by [ADR-0092](0092-find-stashes-in-reftable-repositories.md); [ADR-0077](0077-read-stashes-with-a-typed-log-run.md), [ADR-0080](0080-threat-model-for-reading-a-repository.md).

Moved from the old decisions file: Decisions of 2026-12-08, items 10 to 15. The [source map](source-map.md) lists where every part of that file went.
