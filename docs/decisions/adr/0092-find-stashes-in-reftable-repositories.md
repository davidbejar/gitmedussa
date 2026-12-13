# ADR-0092: Find stashes in reftable repositories with one listing after the history starts

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-09 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record decides how stashes are found in repositories that use Git's newer reftable format, and how unusual stash records are read: as Git itself reads them.

## Context

In the ordinary ("files") format the stash record is a plain file, `logs/refs/stash`, that gitMedussa can read itself without running Git. In the reftable format (Git 2.45 and newer) refs and their logs are in binary tables, so iteration 3 showed no stashes there (item 11 of 2026-12-08), and an unusual record (a link, a FIFO, oversize, malformed) showed none either (item 13). The history load waits up to 250 ms for the stashes so that they are drawn right on first show. These are the maintainer's answers on the design of the fixes package.

## Options considered

The record names no alternatives.

## Decision

Answered by the maintainer on the design of the fixes package for items 11 and 13 above.

- **1.** Repositories in the reftable format: the history run starts first; one listing run (`git log
  -g refs/stash`) starts right after it, only in reftable repositories; the ids go to the
  history's stdin when the listing ends. The rule for Git runs for the stashes becomes "none in
  an ordinary repository; in a reftable repository the format check and one listing, after the
  history has started".
- **2.** The gate is a separate new typed run, `rev-parse --show-ref-format`, started only when an entry
  named `reftable` exists in the common dir. The open run of ordinary repositories stays exactly
  as pinned.
- **3.** A late listing: the history rows wait for the listing, also past 250 ms, so stashes are right
  on first show.
- **4.** An unusual stash record line: Git's own line rule is followed exactly (a port of
  `show_one_reflog_ent`): what Git skips is skipped and the rest kept, so the list and the
  `stash@{n}` numbers match `git stash list`.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- An ordinary repository costs no Git run for the stashes; a reftable repository costs the format check and one listing.
- A known difference from Git: when no line of `logs/refs/stash` can be read, Git falls back to `logs/refs/refs/stash`; gitMedussa does not. Kept as it is on 2026-12-09 (item 12 of [ADR-0096](0096-answer-iteration-3s-open-questions.md)).

## As built

How the fixes package built it (a working choice): [How stashes are found](../../architecture/notes/stashes.md). Code: [`crates/gitmedussa-core/src/load/stashes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/stashes.rs). See [Loading the history](../../architecture/loading-history.md).

## Related

- Amends item 11 of [ADR-0083](0083-accept-iteration-3s-stash-behaviour.md); [ADR-0077](0077-read-stashes-with-a-typed-log-run.md).

Moved from the old decisions file: Decisions of 2026-12-09 (stash gaps). The [source map](source-map.md) lists where every part of that file went.
