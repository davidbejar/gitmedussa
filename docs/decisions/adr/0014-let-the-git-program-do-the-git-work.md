# ADR-0014: Let the `git` program do the Git work

| | |
|---|---|
| Status | Accepted; amended by [ADR-0023](0023-read-through-long-lived-git-processes.md) |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | The start of the project |

This record makes the `git` program, not an in-process library, do the Git work.

## Context

A Git client can read and write repositories through a library linked into the program (libgit2, gitoxide) or by running the `git` executable. The stack research compared the three on 2026-11-30. Its capability table found that only the executable covers the whole list a full client needs: interactive rebase, push, hooks, credential helpers, signing, LFS, partial clone, fsmonitor, and the coming SHA-256 and reftable defaults. Prior art follows the same arc: the Atom team left libgit2, GitKraken moved to the Git executable, and GitHub Desktop, Zed and VS Code drive `git`. Only the fast commercial clients (Sublime Merge, SmartGit) wrote their own read-only engines ([stack research](../../research/desktop-git-client-stack-options.md)).

## Options considered

- **libgit2 (git2-rs).** For: in process, no process start cost. Against: "intentionally implements only a subset"; no interactive rebase, no hooks API, credentials only through callbacks; its use of the commit-graph file is unclear; in libgit2's own CI a libgit2-based blame was 6.7 times (macOS) and 11.9 times (Windows) slower than `git blame` on a long-history file.
- **gitoxide (gix).** For: Rust, in process, fast at some tasks. Against: no push, no rebase, no stash; blame "performance isn't competitive with Git" by its own status file; about 2 times slower than Git on `log --date-order` over Chromium in a community report.
- **The `git` executable.** For: complete, gets the commit-graph file for free, the documented consensus. Against: a process start per call (measured later at about 9 ms on macOS and 34 to 46 ms on Windows, see [ADR-0023](0023-read-through-long-lived-git-processes.md)).
- **A hybrid** (an in-process reader, Git for writes), as Sublime Merge and SmartGit do. The research said it earns its place only if Windows spawn costs hurt interaction, "at the price of two implementations with different edge cases".

## Decision

> The `git` program does the Git work, as in GitHub Desktop, VS Code, Zed and GitKraken. Reads go through a long-lived `git` process (see "Git read path" below).

The read path sentence refers to [ADR-0023](0023-read-through-long-lived-git-processes.md).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- Behaviour matches the user's own Git, including its config, hooks and credentials when writes arrive in milestone 2.
- Every run of `git` has to be made safe against a hostile repository: options, environment and repository-configured programs ([ADR-0045](0045-never-run-external-diff-programs-or-textconv.md), [ADR-0070](0070-never-run-programs-a-repository-names.md), [ADR-0079](0079-allow-only-typed-git-runs.md), [ADR-0088](0088-strip-git-variables-from-gits-environment.md)).
- The minimum Git version becomes a product requirement ([ADR-0089](0089-require-git-2-31-0.md)).
- Process start cost is paid on every one-shot run, which led to the long-lived readers ([ADR-0023](0023-read-through-long-lived-git-processes.md), [ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md)).

## As built

The engine is `crates/gitmedussa-core/src/git/` ([`crates/gitmedussa-core/src/git`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/git)); every run it can make is a typed run in [`crates/gitmedussa-core/src/git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs). See [The Git process](../../architecture/git-process.md).

## Related

- Amended by [ADR-0023](0023-read-through-long-lived-git-processes.md) (the read path); [ADR-0015](0015-use-the-git-installed-on-the-machine.md) (which Git).

Moved from the old decisions file: Decided table, row "Git engine". The [source map](source-map.md) lists where every part of that file went.
