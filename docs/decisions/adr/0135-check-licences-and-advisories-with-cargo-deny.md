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

Built in iteration 7, package P8.

- `.github/workflows/deny.yml` runs `cargo deny` 0.20.2 (`cargo install --locked`) on pushes to
  iteration and work branches, on pull requests into `main` and by hand: advisories, licences,
  bans (wildcards) and sources. On Mondays it checks advisories only. A second job checks the
  notices ([ADR-0134](0134-third-party-notices-file.md)). The schedule starts once the workflow is
  on `main`.
- `deny.toml` checks the three released targets. Its licence list is explicit; the exceptions are
  gitMedussa's own crates (GPL-3.0-only); no advisory is ignored.
- Checking only those targets hides three hits in `Cargo.lock`, none in any released build (seen on
  2027-01-02): the advisories RUSTSEC-2026-0192 (`ttf-parser` is unmaintained, through GPUI's web
  platform) and RUSTSEC-2026-0752 (a deadlock in `zbus`, through GPUI's Linux platform), and the ISC
  licence of `libloading`, which is not on the list. Whether the check stays limited to the released
  targets was not part of the maintainer's decision.
- Blocking means a failed check: the repository has no rule that stops a merge
  ([releases and supply chain](../../security/releases-and-supply-chain.md#dependency-checks-from-070)).

## Related

- [ADR-0134](0134-third-party-notices-file.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
