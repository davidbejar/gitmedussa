# ADR-0126: The first further feature iteration of milestone 1 is version 0.6.0; 1.0.0 comes after the reviews

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | The first further feature iteration of milestone 1 |

This record gives the first of the further feature iterations of milestone 1 its version, and keeps version 1.0.0 for the end of milestone 1.

## Context

The product's versions follow the maintainer's examples: `0.<iteration>.0` for an iteration, `0.<iteration>.<n>` for its fix rounds, and 1.0.0 at milestone 1; the pattern is a reading of the examples, not a separate decision ([ADR-0106](0106-version-the-product-from-0-4-0.md)). Iteration 5 is 0.5.0 and its fix round 0.5.1. On 2026-12-13 the maintainer added further feature iterations to milestone 1 ([ADR-0125](0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)).

## Options considered

The record names no alternatives.

## Decision

The first of the further feature iterations is version 0.6.0. Version 1.0.0 comes after the security and code reviews, as before.

The versions of any further feature iteration after the first are not decided. The pattern of [ADR-0106](0106-version-the-product-from-0-4-0.md) would suggest 0.7.0 and so on; that is a reading of the pattern, not a decision.

## Consequences

The version lives in the workspace `Cargo.toml`, as before. A release is made only on the maintainer's word for that version ([ADR-0107](0107-release-by-pushing-a-version-tag.md)).

## As built

Not yet in force: the product is at version 0.5.1.

## Related

- [ADR-0106: Version the product: `0.<iteration>.0`, one source in `Cargo.toml`](0106-version-the-product-from-0-4-0.md)
- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [ADR-0107: Release by pushing a version tag; a workflow publishes a pre-release](0107-release-by-pushing-a-version-tag.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator after the documentation push. The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
