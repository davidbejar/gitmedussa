# ADR-0052: Require macOS 27.0

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-05 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 2 |

This record sets the minimum macOS version to 27.0.

## Context

The application runs only on Apple Silicon Macs ([ADR-0016](0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md)). GPUI itself would allow macOS 12.0. A lower minimum means testing and reasoning about older systems, including the Git that older command line tools ship ([ADR-0089](0089-require-git-2-31-0.md)).

## Options considered

The record names no alternatives beyond the lower bound GPUI allows (12.0).

## Decision

From the old "Open" list:

> Minimum macOS 27.0: decided by the maintainer on 2026-12-05. GPUI itself would allow 12.0.

## Consequences

- The macOS 12 case for the minimum Git (a Mac on macOS 12.0 to 12.4 with old command line tools, possibly Apple's Git 2.30.1) no longer applies ([ADR-0089](0089-require-git-2-31-0.md)).
- Users on older macOS versions cannot run gitMedussa.

## As built

The minimum is set in the macOS bundle ([`packaging/macos/Info.plist.in`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/macos/Info.plist.in)); see [Packaging: dmg and Windows installers](../../development/packaging.md).

## Related

- [ADR-0016](0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md), [ADR-0036](0036-use-the-bundle-identifier-io-github-davidbejar-gitmedussa.md), [ADR-0089](0089-require-git-2-31-0.md).

Moved from the old decisions file: Open list, "Minimum macOS 27.0". The [source map](source-map.md) lists where every part of that file went.
