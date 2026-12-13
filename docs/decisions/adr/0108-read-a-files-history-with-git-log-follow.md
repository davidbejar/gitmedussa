# ADR-0108: Read a file's history with a streamed `git log --follow`, plus a run for later commits

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 5 (0.5.0) |

This record reads a file's history with a streamed `git log --follow`, and finds later commits of the file with a second run in the background.

## Context

Iteration 5 brought file history and blame. The history of one path should follow renames, appear quickly, and work from any commit the user came from, including commits on the checked-out branch made after it. Answers of the maintainer in the question dialog on 2026-12-11; the user-facing decisions are in the [design decisions](../../design/decisions.md).

Answered by the maintainer in the question dialog on 2026-12-11. The user-facing decisions are in
the [design decisions](../../design/decisions.md). The runs in the core and the history screen are
built (the sections at the end of this file); the other parts of the iteration are described when
they are built.

## Options considered

The record names no alternatives. `--follow` "is the only way Git gives a file's history across renames"; it takes one path.

## Decision

**Reading the history of a file.**

- The history of one path is a streamed `git log --follow`, which works for a single path only.
  A second run, in the background, looks for later commits of the file between the commit the user
  came from and the checked-out commit (HEAD); the screen offers them as "Show N later commits".
- Measured on the maintainer's Mac (M1 Pro) with git 2.54, on Zed's repository (41,203 commits, no
  commit-graph file): the log of one file with `--follow` gives its first byte after about 20 ms
  and ends after about 0.8 s. It walks the whole history even for a file with one commit.

## Consequences

- A file's history walks the whole history even for a file with one commit, so a repository without the commit-graph file is slower.
- Git follows a name back in time, never forward; following a move after the start needs extra runs (see As built).

## As built

The runs, their options and the measurements are in [The file history runs](../../architecture/notes/file-history-runs.md); the screen is in [The file history screen](../../architecture/notes/file-history-screen.md); the "Uncommitted changes" row is in [The "Uncommitted changes" row of the file history](../../architecture/notes/uncommitted-row.md); the right-click menu that opens it is in [The right-click menu on a file](../../architecture/notes/file-context-menu.md). Code: [`crates/gitmedussa-core/src/file_log`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/file_log), [`crates/gitmedussa/src/history`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/history). See [File history and blame](../../architecture/history-and-blame.md).

## Related

- [ADR-0109](0109-stream-blame-with-git-blame-incremental.md), [ADR-0112](0112-record-file-history-and-blame-figures-without-gating.md), [ADR-0047](0047-compare-a-merge-commit-with-its-first-parent.md).

Moved from the old decisions file: Decisions of 2026-12-11 (interview for iteration 5), Reading the history of a file. The [source map](source-map.md) lists where every part of that file went.
