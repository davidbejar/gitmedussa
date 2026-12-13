# ADR-0016: Support Apple Silicon Macs and Windows on x64 and ARM64

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | The start of the project |

This record limits the supported platforms to macOS on Apple Silicon and Windows on x64 and ARM64.

## Context

Priority 3 asks for one codebase released for Windows and macOS with minimum effort ([ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md)). Each extra platform adds builds, tests and things that can break. The stack research raised "whether Intel Macs are supported (arm64 only, two downloads, or a universal build)" as a maintainer question, and noted that GitHub's Intel macOS runners end after the macOS 15 image retires in Fall 2027 ([stack research](../../research/desktop-git-client-stack-options.md)).

## Options considered

From the research: Apple Silicon only, two macOS downloads (arm64 and x64), or a universal build. The record names no alternatives for Windows or Linux.

## Decision

> macOS on Apple Silicon; Windows on x64 and ARM64. Intel Macs are not supported; a fork can add them. Linux is out of scope.

## Consequences

- CI builds and tests on macOS arm64, Windows x64 and Windows ARM64, and every iteration ships three installers ([ADR-0028](0028-ship-installers-from-every-iteration.md)).
- The minimum macOS was later set to 27.0 ([ADR-0052](0052-require-macos-27.md)).
- Windows is covered by CI; hand trials on Windows are few (see As built).

## As built

The CI workflow ([`.github/workflows/ci.yml`](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/ci.yml)) and the packaging workflow ([`.github/workflows/package.yml`](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/package.yml)) cover the three targets; see [Packaging: dmg and Windows installers](../../development/packaging.md).

What has been tried by hand on Windows, from the old decisions file:

**Windows, tried by the maintainer on 2026-12-10.** gitMedussa's own repository (1,334 commits)
opened on Windows: the first recorded run of a real repository there. Task Manager showed 34.7 MB
(its default column, the private working set, which is not the same measure as the macOS
footprint). The general view and the "Show details" tooltip looked right: "I have not found
anything, this screenshot shows the tooltip and the general view, it looks good to me". On the Mac
with the same repository Activity Monitor showed 84.7 MB at first and 51.1 MB after a while; not
investigated. Still untried: close and quit, glyph edges at scaling, right-to-left text, emoji,
display sleep and wake, and that Stop kills the real `git.exe`.

## Related

- [ADR-0028](0028-ship-installers-from-every-iteration.md), [ADR-0052](0052-require-macos-27.md), [ADR-0017](0017-publish-unsigned-builds.md).

Moved from the old decisions file: Decided table, row "Platforms"; the Windows trial of 2026-12-10. The [source map](source-map.md) lists where every part of that file went.
