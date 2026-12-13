# ADR-0015: Use the Git installed on the machine and bundle none

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | The start of the project |

This record uses the Git already installed on the user's machine and ships none with the application.

## Context

A client that runs `git` ([ADR-0014](0014-let-the-git-program-do-the-git-work.md)) must either bring its own copy or use the user's. The stack research noted that bundling is routine (MinGit for Windows is a 38 MiB zip; dugite-native for macOS arm64 is 39 MiB) but that it "makes the maintainer a security responder": Git for Windows 2.56.1.windows.1 (10 November 2026) fixed six CVEs, including a remote code execution on recursive clone. It listed "whether to bundle Git, use the system Git, or both" among the questions only the maintainer could answer ([stack research](../../research/desktop-git-client-stack-options.md)).

## Options considered

- **Bundle Git** (as GitHub Desktop and Fork do). For: a known version everywhere. Against: about 38 to 39 MiB more per download, and every Git security release must be followed and re-shipped.
- **Use the installed Git.** For: small downloads, the user's own Git and its configuration, security updates come with the system. Against: the version varies; a missing or old Git must be detected and explained.
- **Both.** The research names it; nothing more is recorded.

## Decision

> The Git already installed on the machine. gitMedussa bundles none; it checks the version at start-up and says clearly when Git is missing or too old.

## Consequences

- The application checks `git --version` at start-up and refuses a Git older than the minimum with a clear message ([ADR-0089](0089-require-git-2-31-0.md)).
- On a Mac without the command line tools, Apple's `/usr/bin/git` stand-in is reported as Git not found.
- The installers stay small, and gitMedussa ships no Git security fixes of its own.

## As built

The start-up check is `Git::start` with `MINIMUM_GIT_VERSION` in [`crates/gitmedussa-core/src/git/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/mod.rs); see [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0089](0089-require-git-2-31-0.md) (the minimum version).

Moved from the old decisions file: Decided table, row "Which Git". The [source map](source-map.md) lists where every part of that file went.
