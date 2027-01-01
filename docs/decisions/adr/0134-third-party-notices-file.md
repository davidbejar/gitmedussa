# ADR-0134: Ship a third-party notices file beside the program, for the shipped crates

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | Iteration 7 (version 0.7.0) |

This record decides what the third-party notices file covers and where it is.

## Context

The installers hold no third-party notices file. On 2027-01-01, answering the open questions of [round 0.6.2](../../project/iterations/round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer) (questions 16 and 17), the maintainer decided that 0.7.0 adds one, and left open how it treats a crate that is not shipped, such as `unicode-properties` with its Unicode-3.0 licence.

## Options considered

The other options offered in the question dialog are not recorded here.

## Decision

On what the file covers, the maintainer chose "Shipped crates only; build-only named in the docs": the file is generated at build time for each platform and checked in CI, and `unicode-properties` is named on a documentation page.

On where it is, the maintainer chose "A file beside the program, linked from About".

## Consequences

The notices that travel with the program list what is in the program; crates used only to build it are named in the documentation.

## As built

Not built.

## Related

- [ADR-0135](0135-check-licences-and-advisories-with-cargo-deny.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
