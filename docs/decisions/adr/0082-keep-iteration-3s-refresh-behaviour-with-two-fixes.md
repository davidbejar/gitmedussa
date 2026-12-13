# ADR-0082: Keep how a refresh treats a hidden window, a rebuild and a failure; fix two details

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record keeps iteration 3's refresh behaviour as built, with two changes: a limit on catch-up refreshes for unwatched repositories, and the refresh origin for ahead and behind counts started by an automatic refresh.

## Context

Iteration 3 built automatic refresh ([ADR-0063](0063-watch-the-git-folder-and-the-working-files.md) to [ADR-0069](0069-stop-a-silent-refresh-after-45-seconds.md)). Its packages reported behaviours that needed the maintainer's view: what a hidden window does, how a rebuild looks, what happens when it fails, and the measured time from a change on disk to the view. These are answers of the interview of 2026-12-08 (introduced in [ADR-0081](0081-investigate-memory-kept-by-refresh-and-large-diffs.md)).

## Options considered

The record names no alternatives.

## Decision

**Refresh behaviour**

- **3.** A minimised window never refreshes; a manual Refresh runs even when the window is hidden.
  Accepted.
- **4.** Visible rows freeze during a rebuild until the anchor row arrives again. Accepted.
- **5.** A rebuild that fails part way keeps the partial rows and shows "Refresh failed. What is shown
  may be out of date."; it cannot keep the old view. Kept as it is.
- **6.** A repository that cannot be watched: no catch-up refresh on window return when a refresh ran in
  the last 1.5 minutes. The period is a parameter in code (90 s for now). It applies only to
  unwatched repositories; a watched repository keeps its cheap catch-up on every return. (Fixes
  package.)
- **7.** A labels-only change waits for the full comparison (about 0.6 s on 100,000 commits). The faster
  path (labels at once, verify afterwards) goes to a later optimisation round.
- **8.** Ahead/behind counts started by an automatic refresh run with the Refresh origin (they stop by
  themselves after 45 s with a note); at first open and on a manual Refresh they stay the user's.
  (Fixes package.)
- **9.** Signal-to-view times (edit about 350 ms, new branch about 960 ms, commit about 935 ms, manual
  refresh about 605 ms): left as they are. An optimisation round is to be considered in the
  roadmap for milestone 2 or 3. (Data set not confirmed; package 14b measures a small and a large
  repository.)

## Consequences

- Items 6 and 8 were built in a fixes package of iteration 3.
- The labels-only faster path and the signal-to-view times wait for an optimisation round in milestone 2 or 3 ([roadmap, Milestones 2 to 4](../../project/roadmap.md#milestones-2-to-4)).

## As built

See [The file watcher](../../architecture/watcher.md) and [Loading the history](../../architecture/loading-history.md).

## Related

- Amends [ADR-0066](0066-fall-back-when-a-folder-cannot-be-watched.md); [ADR-0064](0064-refresh-automatically-only-while-the-window-can-be-seen.md), [ADR-0065](0065-keep-the-users-place-across-a-refresh.md), [ADR-0069](0069-stop-a-silent-refresh-after-45-seconds.md), [ADR-0096](0096-answer-iteration-3s-open-questions.md).

Moved from the old decisions file: Decisions of 2026-12-08, items 3 to 9. The [source map](source-map.md) lists where every part of that file went.
