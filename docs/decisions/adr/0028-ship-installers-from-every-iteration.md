# ADR-0028: Ship installers for both systems from every iteration

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | Iteration 0 |

This record makes every iteration end with installable builds for both systems, made by CI.

## Context

The pull request that ends an iteration carries "a demo checklist for the maintainer, for the Mac and for Windows" and "the installers, with where to download them" ([The end-of-iteration report](../../project/iteration-process.md#the-end-of-iteration-report)). The reasoning for building installers from the first iteration is not recorded.

## Options considered

The record names no alternatives.

## Decision

> Every iteration ends with a runnable application on both systems, built by CI: a `.dmg` for macOS and a Windows installer for x64 and for ARM64, unsigned.

## Consequences

- Packaging was built in iteration 0 (package d), including the choice of installer tool ([ADR-0037](0037-build-windows-installers-with-inno-setup.md)).
- Each release from 0.4.1 publishes the three installers ([ADR-0107](0107-release-by-pushing-a-version-tag.md)).

## As built

The packaging workflow is [`.github/workflows/package.yml`](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/package.yml); see [Packaging: dmg and Windows installers](../../development/packaging.md).

## Related

- [ADR-0016](0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md), [ADR-0017](0017-publish-unsigned-builds.md), [ADR-0037](0037-build-windows-installers-with-inno-setup.md).

Moved from the old decisions file: Decided table, row "Installers from the start". The [source map](source-map.md) lists where every part of that file went.
