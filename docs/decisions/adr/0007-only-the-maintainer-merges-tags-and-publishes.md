# ADR-0007: Only the maintainer merges into main, tags or publishes

| | |
|---|---|
| Status | Accepted; amended by [ADR-0025](0025-run-each-iteration-on-its-own-branch.md) and [ADR-0107](0107-release-by-pushing-a-version-tag.md) |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | The start of the project |

This record keeps every irreversible publishing step with the maintainer: merging into main, tagging, publishing and starting the next iteration.

## Context

Agents can work for long periods while the maintainer is away. Merging into main, pushing a tag or publishing a release cannot be quietly undone and speaks for the project in public. The maintainer wanted those steps to need his word every time.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md` today:

> - **The maintainer releases.** Never merge into main, tag, publish, or start the next iteration without an explicit instruction, including when the maintainer is away. The pull request that ends an iteration is the only one opened without asking. A release is made by pushing the version tag (see Versions). A subagent pushes it only on the maintainer's explicit word for that version, each time, after the maintainer has merged the pull request (for example when the maintainer says to release 0.4.1). Never without that instruction.

The first version (2026-11-30) read: "Never merge, tag, publish or open the next pull request without an explicit instruction, including when the maintainer is away." On 2026-12-03 the iteration pull request became the one opened without asking ([ADR-0025](0025-run-each-iteration-on-its-own-branch.md)); on 2026-12-11 the release by tag was added ([ADR-0107](0107-release-by-pushing-a-version-tag.md)).

## Consequences

- Each iteration ends in one pull request that the maintainer merges; nothing reaches main otherwise ([ADR-0011](0011-never-commit-to-main.md)).
- A release waits for the maintainer even when everything is ready.

## As built

The rule is in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md). How a release is made is in [Making a release](../../development/release.md) and [Packaging: dmg and Windows installers](../../development/packaging.md).

## Related

- Amended by [ADR-0025](0025-run-each-iteration-on-its-own-branch.md) and [ADR-0107](0107-release-by-pushing-a-version-tag.md).
- [ADR-0011](0011-never-commit-to-main.md) (never commit to main).

Moved from the old decisions file: `CLAUDE.md`, Working method. The [source map](source-map.md) lists where every part of that file went.
