# ADR-0088: Remove every `GIT_*`, pager and editor variable from Git's environment

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Security |
| Applies from | Iteration 3 |

This record decides the environment Git runs in: the user's environment, minus every `GIT_*` variable and the pager and editor variables, plus gitMedussa's own fixed variables.

## Context

Environment variables change what Git does: `GIT_DIR` and its kin redirect it, `GIT_CONFIG_*` add configuration, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS` name programs. A user's shell may carry any of them, and they would apply to every run. But Git also needs the user's own environment (home folder, `PATH`, proxies) to find its configuration and work as the user's Git does. This was item 31 of the interview of 2026-12-08; the threat model around it stays a proposal ([ADR-0080](0080-threat-model-for-reading-a-repository.md)).

## Options considered

- **Remove `GIT_*` and the pager and editor variables, inherit the rest** (taken).
- **An allow-list of inherited variables**, "closer to 'a fixed list' but at risk of breaking Git for Windows, which CI covers and this Mac cannot" (refused).

## Decision

Item 31 of the decisions of 2026-12-08:

> The Git engine's environment rule is decided: Git inherits the environment except every `GIT_*` variable and the pager and editor variables, which are removed; gitMedussa then sets its own fixed ones. The threat model for reading a repository stays a proposal until the security pass at the end of milestone 1 (see "PROPOSAL, for the maintainer: threat model for reading a repository").

From the threat model's environment bullet:

> Decided 2026-12-08: Git inherits the environment except every `GIT_*` variable and the pager and editor variables, which are removed; gitMedussa then sets its own fixed ones. The alternative, an allow-list of inherited variables, closer to "a fixed list" but at risk of breaking Git for Windows, which CI covers and this Mac cannot, was refused.

## Consequences

- Because every `GIT_*` variable goes, a user's `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM` or `GIT_CONFIG_NOSYSTEM` goes too: Git then reads the default user and system config even if the user redirected them.
- The engine's fixed variables include `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1`, `GIT_ALLOW_PROTOCOL=none` and `LC_ALL=C`. The full list is in [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md).

## As built

[`crates/gitmedussa-core/src/git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs); see [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md) and [The Git process](../../architecture/git-process.md).

## Related

- Part of [ADR-0080](0080-threat-model-for-reading-a-repository.md); [ADR-0079](0079-allow-only-typed-git-runs.md).

Moved from the old decisions file: Decisions of 2026-12-08, item 31; threat model, environment. The [source map](source-map.md) lists where every part of that file went.
