# ADR-0085: Accept five known limits of the file watcher and fix two

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 fixes |

This record accepts the file watcher's known limits on both systems and fixes two of them: a moved repository on Windows, and `core.ignoreCase=false` on a case-insensitive volume.

## Context

The native watcher ([ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md)) inherits the limits of FSEvents and `ReadDirectoryChangesW`. The iteration 3 packages reported each case. These are answers of the interview of 2026-12-08.

## Options considered

The record names no alternatives.

## Decision

- **18.** Windows: a renamed or moved repository folder is detected by checking `still_valid()` on window
    return and on each refresh, then showing "This repository is no longer there."; the
    documentation is corrected. (Fixes package.)
- **19.** Windows 8.3 short names of `.git` are misclassified as working files. Known limitation; nothing
    built.
- **20.** A repository with `core.ignoreCase=false` on a case-insensitive volume: guard (report no
    ignored folders). (Fixes package.)
- **21.** Network volumes are refused by the watcher. Accepted; goes into the documentation of
    limitations.
- **22.** A change to `config` causes a full rescan. Accepted.
- **23.** A needless rescan when the repository was written about 100 ms before opening. Documented as a
    known behaviour; nothing built.
- **24.** On Windows a repository folder cannot be deleted while gitMedussa has it open. Accepted.

## Consequences

- Items 18 and 20 were built in a fixes package. Item 3 of the answers of 2026-12-09 folded the extra `git config` run for `ignoreCase` into the run that reads the conversion settings ([ADR-0096](0096-answer-iteration-3s-open-questions.md)).
- Items 19, 21, 23 and 24 are in the list of known issues of the documentation iteration ([ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)).

## As built

See [The file watcher](../../architecture/watcher.md) and [Known limits](../../guide/limits.md).

## Related

- [ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md), [ADR-0084](0084-read-the-ignored-folder-list-when-ignore-rules-change.md).

Moved from the old decisions file: Decisions of 2026-12-08, items 18 to 24. The [source map](source-map.md) lists where every part of that file went.
