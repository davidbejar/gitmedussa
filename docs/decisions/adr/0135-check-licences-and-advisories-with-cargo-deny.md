# ADR-0135: Check licences and advisories with `cargo deny` in CI

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Security |
| Applies from | Iteration 7 (version 0.7.0) |

This record decides what the `cargo deny` job in CI blocks.

## Context

CI runs no advisory or licence check. On 2027-01-01 the maintainer decided that 0.7.0 adds a `cargo deny` job ([round 0.6.2](../../project/iterations/round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer), question 17).

## Options considered

The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Licences block; advisories block PRs and run weekly". An exception is written in `deny.toml` with its reason.

## Consequences

A pull request can be stopped by a licence or by an advisory. The weekly run looks at advisories also when no pull request is open.

## As built

Not built.

## Related

- [ADR-0134](0134-third-party-notices-file.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
