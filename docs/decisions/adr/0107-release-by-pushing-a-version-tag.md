# ADR-0107: Release by pushing a version tag; a workflow publishes a pre-release

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | 0.4.1 |

This record makes a release by pushing a `v<version>` tag on main: a workflow checks the tag, builds the three installers and publishes a pre-release. A subagent pushes the tag only on the maintainer's word.

## Context

Until 0.4.1 the installers existed only as CI artifacts of each iteration ([ADR-0028](0028-ship-installers-from-every-iteration.md)). Releases stay in the maintainer's hands ([ADR-0007](0007-only-the-maintainer-merges-tags-and-publishes.md)). The reasoning for a tag-driven workflow is not recorded.

## Options considered

The record names no alternatives.

## Decision

**Tags and releases.**

- Each version from 0.4.1 on gets a git tag `v<version>` on main and a GitHub release with the
  three installers (the `.dmg`, and the Windows installers for x64 and ARM64).
- The tag `v0.4.0` marks the main of 2026-12-11 (commit `e7dfba7`, the merge of pull request #25).
  It has no release. The first public release is 0.4.1.
- A release is made by a CI workflow that runs when the tag is pushed. It checks that the tag
  equals the version in `Cargo.toml` and that the commit is on main, builds the three installers
  from that commit and publishes the release. The workflow is described in
  [packaging and installers](../../development/packaging.md).
- Every release below 1.0.0 is marked as a pre-release, with a note that the installers are
  unsigned and how to open them on macOS and Windows.
- Claude (a subagent) pushes the tag, but only on the maintainer's explicit word each time, after
  the maintainer has merged the pull request (for example when the maintainer says to release
  0.4.1). Never without that instruction.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- 0.4.0 has a tag but no release; 0.4.1 is the first public release.
- The release workflow refuses a tag that does not match `Cargo.toml` or a commit not on main.

## As built

[`.github/workflows/release.yml`](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/release.yml) and [`packaging/release/release.sh`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/release/release.sh); see [Making a release](../../development/release.md) and [Packaging: dmg and Windows installers](../../development/packaging.md).

## Related

- Amends [ADR-0007](0007-only-the-maintainer-merges-tags-and-publishes.md); [ADR-0106](0106-version-the-product-from-0-4-0.md), [ADR-0017](0017-publish-unsigned-builds.md).

Moved from the old decisions file: Decisions of 2026-12-11, Tags and releases. The [source map](source-map.md) lists where every part of that file went.
