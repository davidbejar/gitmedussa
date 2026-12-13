# ADR-0084: Read the ignored-folder list again when ignore rules change

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 3 fixes |

This record keeps the watcher's list of ignored folders current by reading it again when a file of ignore rules changes, and when a listed folder's own path changes.

## Context

The watcher discards events from folders Git ignores without running Git ([ADR-0063](0063-watch-the-git-folder-and-the-working-files.md)). That only works while its list of ignored folders is current. Iteration 3 first connected the list in a way that missed some changes: a deleted ignored folder replaced by a file of the same name, a renamed folder that held a `.gitignore`. These are answers of the interview of 2026-12-08, built in the fix round after iteration 3.

## Options considered

The record names no alternatives. Two choices of the building package's author were put to the maintainer on 2026-12-10 and confirmed ("Both stand (Recommended)"); they are in the implementation note.

## Decision

**Watcher**

- **16.** Ignored folders: the list is connected through a small watcher change: a separate class for
    changes to ignore-rule files: any `.gitignore` in the work tree, `.git/info/exclude` and
    `.git/info/sparse-checkout`. The global ignore file outside the repository is not watched; the
    window-return catch-up and a manual Refresh cover it. The folder read runs after open, on
    INDEX, on that class, on RESCAN, on the window-return
    catch-up and on a manual refresh; an ordinary file edit costs one status read. (Fixes
    package.)

- **17.** A deleted ignored folder replaced by a file of the same name is missed until the next change
    (`IgnoredDirs::covers` matches the folder's own path). Known issue; fixed in the same watcher
    change as item 16.

Item 5 of the answers of 2026-12-09 ([ADR-0096](0096-answer-iteration-3s-open-questions.md)) chose to fix gaps 1 and 2 in the fix round and keep an excludes file inside the work tree as a known limit.

## Consequences

- An ordinary file edit costs one status read; a change of ignore rules costs one folder read on top (usually two `git` processes).
- Gap 3 stays a known limit: an excludes file (`core.excludesFile`) inside the work tree does not make the list be read again; the window-return catch-up and a manual Refresh do.

## As built

How it was built, what raises the class on each system, the cost, the gaps closed and the two confirmed choices: [The ignored-folder list and the watcher](../../architecture/notes/ignored-folders.md). Code: [`crates/gitmedussa-core/src/watch/classify.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/classify.rs), [`crates/gitmedussa-core/src/work_tree/ignored.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/work_tree/ignored.rs). See [The file watcher](../../architecture/watcher.md).

## Related

- [ADR-0063](0063-watch-the-git-folder-and-the-working-files.md), [ADR-0085](0085-accept-the-watchers-known-limits.md), [ADR-0096](0096-answer-iteration-3s-open-questions.md).

Moved from the old decisions file: Decisions of 2026-12-08, items 16 and 17. The [source map](source-map.md) lists where every part of that file went.
