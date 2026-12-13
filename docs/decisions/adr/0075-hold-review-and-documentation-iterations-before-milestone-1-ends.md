# ADR-0075: Add code review and documentation iterations, with a security pass, before milestone 1 is complete

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | After iteration 5 |

This record adds one or more iterations of code review and documentation at the end of milestone 1, before it can be called complete, with a security pass among them.

## Context

The feature iterations left open points, proposals and known issues (many records in this collection are proposals awaiting the maintainer). The reasoning for review iterations is not recorded beyond the decision's text.

## Options considered

The record names no alternatives.

## Decision

From the roadmap, "After iteration 5: code review and documentation" (now [After iteration 5](../../project/iterations/code-review-and-documentation.md)):

> Decided 2026-12-06 by the maintainer: at the end of milestone 1 there will be one or more iterations of code review and documentation, and milestone 1 cannot be called complete before them. Their number and content are decided when iteration 5 is done, in an interview. Only after them is milestone 1 complete. The maintainer then tries it on the Mac and in the Windows virtual machine before milestone 2 is planned.

> Decided 2026-12-08: one task of this iteration is a security pass. It decides the threat model for reading a repository, which stays a proposal until then.

> Decided 2026-12-08: this documentation work includes a list of known issues and limitations, from the decisions of 2026-12-08 in the architecture decisions:
>
> - A branch or tag pointing at a stash's own commit draws that stash as an ordinary commit with its helper commits visible (item 12).
> - An unusual stash record (a link, a FIFO, oversize, malformed) shows no stash rows, until fixed (item 13).
> - A hand-edited or crafted stash record line can show a commit no branch reaches; it shows more, never hides (item 14, a threat model residual).
> - Windows 8.3 short names of `.git` are misclassified as working files (item 19).
> - Network volumes are refused by the watcher (item 21).
> - A needless rescan when the repository was written about 100 ms before opening (item 23).
> - On Windows a repository folder cannot be deleted while gitMedussa has it open (item 24).
> - A Git process that cannot be killed is given up after 30 s and stays a zombie until exit on macOS (item 27).

The items are recorded in [ADR-0083](0083-accept-iteration-3s-stash-behaviour.md) (12 to 14), [ADR-0085](0085-accept-the-watchers-known-limits.md) (19 to 24) and [ADR-0086](0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md) (27).

## Consequences

- The threat model stays a proposal until that pass ([ADR-0080](0080-threat-model-for-reading-a-repository.md)).
- The known issues list draws on [ADR-0083](0083-accept-iteration-3s-stash-behaviour.md), [ADR-0085](0085-accept-the-watchers-known-limits.md) and [ADR-0086](0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md).

## As built

Not yet held. Their number and content are decided in an interview after iteration 5.

## Related

- [ADR-0024](0024-build-milestone-1-as-a-read-only-viewer.md), [ADR-0080](0080-threat-model-for-reading-a-repository.md).

Source: Roadmap, "After iteration 5: code review and documentation". This was not in the old decisions file; it is taken from the roadmap. That section is now the page [After iteration 5](../../project/iterations/code-review-and-documentation.md).
