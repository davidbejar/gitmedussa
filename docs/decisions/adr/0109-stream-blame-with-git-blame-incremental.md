# ADR-0109: Stream blame with `git blame --incremental`, moved and copied lines off

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 5 (0.5.0) |

This record streams blame with `git blame --incremental` and reads the file's text separately, with moved-line and copied-line detection off at every start.

## Context

Blame of a long file with a long history takes seconds. The usual porcelain format prints nothing until the end, so the user would wait for the whole result. Answers of the maintainer in the question dialog on 2026-12-11.

## Options considered

- **`--porcelain`**: "prints nothing until it ends, so it cannot show partial results".
- **`--incremental`** (taken): reports lines out of order, newest commits first, without the file's text.

## Decision

**Blame.**

- Blame is a streamed `git blame --incremental`. `--porcelain` prints nothing until it ends, so it
  cannot show partial results. `--incremental` reports lines out of order, newest commits first,
  and does not include the file's text; the text is read separately.
- Measured on the same machine and repository, for a 13,462-line file with 2,815 commits: the first
  bytes after about 25 ms and the end after 3.1 s; with the moved-lines switch (`-M`) 5.6 s; with
  the copied-lines switch (`-C`) 13.7 s and about 600 MB in the git process.
- The two switches are off at every start. Closing the screen or selecting another commit stops the
  git run.

## Consequences

- The text is read through the long-lived object reader, and blame entries are applied as they arrive.
- With `-C`, Git can take 13.7 s and about 600 MB on the measured file, which is why the switches start off.

## As built

How the core runs blame, the options it pins and why, the model and the parser: [Blame in the core](../../architecture/notes/blame-core.md). The File view and its gutter: [The File view and the blame gutter](../../architecture/notes/file-view-and-blame-gutter.md). Code: [`crates/gitmedussa-core/src/blame`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/blame), [`crates/gitmedussa/src/history/file_view`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/history/file_view). See [File history and blame](../../architecture/history-and-blame.md).

## Related

- [ADR-0108](0108-read-a-files-history-with-git-log-follow.md), [ADR-0112](0112-record-file-history-and-blame-figures-without-gating.md).

Moved from the old decisions file: Decisions of 2026-12-11 (interview for iteration 5), Blame. The [source map](source-map.md) lists where every part of that file went.
