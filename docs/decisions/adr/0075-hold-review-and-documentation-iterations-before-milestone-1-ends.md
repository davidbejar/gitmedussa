# ADR-0075: Hold code review and documentation iterations before milestone 1 is complete

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | After iteration 5 |

This record adds one or more iterations of code review and documentation at the end of milestone 1, before it can be called complete, with a security pass among them.

## Context

Feature iterations leave open points, proposals and known issues behind (many records in this collection are proposals awaiting the maintainer). A milestone that ends straight after its last feature would ship them unreviewed. The threat model for reading a repository could not be settled feature by feature.

## Options considered

The record names no alternatives.

## Decision

From the roadmap, "After iteration 5: code review and documentation":

> Decided 2026-12-06 by the maintainer: at the end of milestone 1 there will be one or more iterations of code review and documentation, and milestone 1 cannot be called complete before them. Their number and content are decided when iteration 5 is done, in an interview. Only after them is milestone 1 complete. The maintainer then tries it on the Mac and in the Windows virtual machine before milestone 2 is planned.

> Decided 2026-12-08: one task of this iteration is a security pass. It decides the threat model for reading a repository, which stays a proposal until then.

> Decided 2026-12-08: this documentation work includes a list of known issues and limitations, from the decisions of 2026-12-08.

## Consequences

- The threat model stays a proposal until that pass ([ADR-0080](0080-threat-model-for-reading-a-repository.md)).
- The known issues list draws on [ADR-0083](0083-accept-iteration-3s-stash-behaviour.md), [ADR-0085](0085-accept-the-watchers-known-limits.md) and [ADR-0086](0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md).

## As built

Not yet held. Their number and content are decided in an interview after iteration 5.

## Related

- [ADR-0024](0024-build-milestone-1-as-a-read-only-viewer.md), [ADR-0080](0080-threat-model-for-reading-a-repository.md).

Moved from the old decisions file: Roadmap, "After iteration 5: code review and documentation". The [source map](source-map.md) lists where every part of that file went.
