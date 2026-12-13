# ADR-0023: Read through long-lived `git` processes; start `git` for each write

| | |
|---|---|
| Status | Accepted; amended by [ADR-0042](0042-build-the-long-lived-git-process-in-iteration-2.md) |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 2 (see ADR-0042) |

This record decides how gitMedussa reads a repository: through a few `git` processes kept open, while writes start `git` each time.

## Context

The `git` program does the Git work ([ADR-0014](0014-let-the-git-program-do-the-git-work.md)). A one-shot `git` run pays a process start on every call, and the stack research had found that cost unmeasured on Windows, "the single most important engine question for a Windows client that shells out". A spike measured it on GitHub-hosted machines (`spikes/git-cost`). Reads such as file contents for diffs, objects and blame input happen often and interactively; writes such as a commit or a push are rare and slow anyway.

## Options considered

- **Start `git` for every read.** Against: about 9 ms on macOS, 34 ms on Windows x64 and 46 ms on Windows ARM64 per start.
- **Long-lived `git` processes for reads** (taken). For: an open process answers in about 0.05 ms.
- **An in-process Git library for reads.** Refused: "No in-process Git library." The research had said such a reader earns its place only if spawn costs hurt interaction.

## Decision

> One or a few long-lived `git` processes are kept open for reads (objects, diffs, blame input). Writes such as commit or push start `git` each time. No in-process Git library. Starting `git` costs about 9 ms on macOS, 34 ms on Windows x64 and 46 ms on Windows ARM64 (GitHub-hosted machines); an open process answers in about 0.05 ms.

`CLAUDE.md` words it as: "From iteration 2, reads go through a long-lived `git` process; iteration 1 reads the history with one streaming `git` run per load."

## Consequences

- When the long-lived process is built was refined: iteration 2, with its first user ([ADR-0042](0042-build-the-long-lived-git-process-in-iteration-2.md)).
- One `git cat-file --batch` per open repository serves file contents ([ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md)); a diff opens two more readers ([ADR-0058](0058-open-two-more-readers-while-a-diff-is-open.md)).
- The history itself is still a streamed one-shot `git log` per load.
- A long-lived reader has no end-of-reply mark for some commands, which is why the changed-file list uses short runs ([ADR-0057](0057-list-changed-files-with-two-diff-tree-runs.md)).

## As built

The reader is `ObjectReader` in [`crates/gitmedussa-core/src/git/object_reader.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs); see [The Git process](../../architecture/git-process.md).

## Related

- Amends [ADR-0014](0014-let-the-git-program-do-the-git-work.md); amended by [ADR-0042](0042-build-the-long-lived-git-process-in-iteration-2.md); [ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md).

Moved from the old decisions file: Decided table, row "Git read path". The [source map](source-map.md) lists where every part of that file went.
