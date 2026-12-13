# ADR-0017: Publish unsigned builds

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | The start of the project |

This record publishes the installers without code signing or notarisation.

## Context

The stack research found that macOS distribution with Developer ID signing and notarisation needs the Apple Developer Program at 99 USD per year, with no fee waiver for individuals. On Windows an unsigned app meets a SmartScreen warning whose reputation resets with each version, and Smart App Control on fresh Windows 11 installs can block it. The Windows routes out (Azure Artifact Signing, SignPath Foundation, the Microsoft Store) depend on the maintainer's country and legal form ([stack research](../../research/desktop-git-client-stack-options.md)).

## Options considered

From the research: sign and notarise on macOS (99 USD per year); on Windows, Azure Artifact Signing (from 9.99 USD per month, individuals only in the US and Canada), SignPath Foundation (free for qualifying open-source projects, signs as "SignPath Foundation"), the Microsoft Store (signs MSIX packages), or ship unsigned.

## Decision

> Unsigned builds published on GitHub. Code signing and notarisation can be added later without changing the application.

## Consequences

- Users see operating-system warnings on both systems and must open the installers by hand; every pre-release carries a note on how ([ADR-0107](0107-release-by-pushing-a-version-tag.md)).
- The roadmap lists "Unsigned installers trigger operating-system warnings on both systems" among the [known risks](../../project/roadmap.md#known-risks-carried-in).
- What changes when signing is added is described in [packaging](../../development/packaging.md#what-changes-when-signing-is-added).

## As built

[Packaging: dmg and Windows installers](../../development/packaging.md) describes installing an unsigned build and what changes when signing is added. See also [Releases and supply chain](../../security/releases-and-supply-chain.md).

## Related

- [ADR-0028](0028-ship-installers-from-every-iteration.md), [ADR-0107](0107-release-by-pushing-a-version-tag.md).

Moved from the old decisions file: Decided table, row "Releases". The [source map](source-map.md) lists where every part of that file went.
