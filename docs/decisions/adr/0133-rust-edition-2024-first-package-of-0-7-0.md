# ADR-0133: Move to Rust edition 2024 and its formatting as the first code package of 0.7.0

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 7 (version 0.7.0) |

This record says when and how the workspace moves to Rust edition 2024.

## Context

The workspace is on Rust edition 2021 and GPUI on 2024. On 2026-12-30 the maintainer decided the move for version 0.7.0 ([ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md)).

## Options considered

The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Edition and its formatting, as the first package": the move is made before any feature branch, with the 2024 formatting in a commit of its own.

On which code counts as sensitive, the maintainer chose "Also the edition 2024 move": an Opus writer and an Opus reviewer.

## Consequences

Every later package of the iteration is cut from code already in edition 2024.

## As built

Not built.

## Related

- [ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
