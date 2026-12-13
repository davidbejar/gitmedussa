# ADR-0096: Confirm or change twenty open choices of iteration 3: watcher, GPUI pin, ignored folders, stashes, notes

| Field | Value |
|---|---|
| Status | Amended by [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md) (item 2; parts are working choices, marked in the Decision) |
| Date | 2026-12-09 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Fix round after iteration 3 |

This record holds the maintainer's answers to the twenty open questions of iteration 3, put in the question dialog on the night of 2026-12-09. Several answers confirm or change other records; each is linked from there.

## Context

Iteration 3 ended with many working choices and open questions: the watcher rule, the GPUI pin, extra Git processes, ignored-folder gaps, labels, stash details, ahead and behind at 400 branches. The old list of open questions of the iteration 3 outcome held 20 entries.

## Options considered

Each answer quotes the option the maintainer chose; where the text quotes the option, the other options are not recorded.

## Decision

**The question rounds of the night of 2026-12-09.** The old list of open questions of the iteration
3 outcome held 20 entries (19 bullets and the stray-file history). Of these, 17 became 18 of the
rows below (some bundled bullets split in two, three stash bullets share item 17), one was not asked
(see below), and two stayed open. Items 13 and 16 are new. That is 20 items: 18 from the old list
and 2 new, put to the maintainer in the question dialog. The answers are quoted. The meaning after
each answer is the main agent's reading. Items for the fix round after iteration 3 are candidates,
not planned work: the round needs its own explanation and go.

- **1.** The watcher pick rule ("lower idle memory wins; within 1 MB, fewer dependencies") and the native
  watcher: "Rule and pick stand". The rule is no longer a PROPOSAL. Windows stays unmeasured.
- **2.** Move the GPUI pin past the upstream display-sleep fix: Asked "In the fix round" with a benchmark
  before and after; answer: "1, but we dont need to rerun the benchmarks". In the fix round, with
  the full tests (the option's text said "with the full tests and a benchmark run before and
  after"), without an extra benchmark run. (Note: superseded on 2026-12-10: the pin move is now a
  larger package with a benchmark before and after; see the GPUI pin decision of 2026-12-10
  below.)
- **3.** The extra `git config` run for `ignoreCase`: "Fold into existing run". The value is read in the
  run that already reads the conversion settings, in the fix round. The `ignoreCase` cache was not
  built, because it cannot be exact.
- **4.** An index change costs 5 Git processes instead of 2: "Accept, look at 14b figures". Accepted. The
  option's text said: "Accept it for now. The new change-to-view and idle processor measurements
  will show whether it matters; reduce it only if they do." The 14b change-to-view runs create a
  new untracked file, so they do not exercise an index change; the 5-process cost itself is not
  measured by them.
- **5.** Ignored-folder gaps: "Fix 1 and 2 in the fix round". In the fix round: a rename of a folder that
  holds a `.gitignore`, and a change on a listed folder's own path (which closes the Windows gap).
  An excludes file inside the work tree stays a known limit.
- **6.** A stopped or failed read of the ignored folders in an automatic refresh (one retry after 3
  minutes, then wait; a failed read empties the list; after a refresh that Git stopped, a manual
  one or the retry itself, a stale folder list reads nothing until a change on disk, a lost watch
  or a manual Refresh): "It stands". No change.
- **7.** "The repository is gone" needs both an invalid watcher and a missing path (on Windows x64 a
  repository folder cannot be renamed while a Git child holds it): "It stands". No change.
- **8.** Manual Refresh: button placement (the toolbar button has no place in the mockup), Cmd+R and F5 in
  the filter box, the glyph: "Accept, check glyph on Windows". Accepted. The chosen option's text
  said: "if it renders badly, the fix round replaces it with a drawn icon".
- **9.** The error page disappears when a background refresh succeeds: "Yes, it vanishes". No change.
- **10.** The labels "Show the rows loaded" and "History is incomplete.", and two notes at once: "Keep
  labels, one note at a time". In the fix round the status bar shows only the more important note,
  incomplete history first.
- **11.** Smaller batches for the first load and a rebuild: "Measure first, in the fix round". A
  measurement first, in the fix round.
- **12.** Git's fallback file for an unreadable stash log: "No, keep as it is". A known, rare difference
  from `git stash list`.
- **13.** Ahead and behind falling back at 400 tracking branches (new, from the refs run): "Look at it in
  the fix round". In the fix round. A note: the question as put to the maintainer said "the full
  count took about 540 ms", which was imprecise. The 539.7 ms is the step's own time in
  checked-out-only mode: the 500 ms budget was reached, the full count was cut, and the product
  fell back to the checked-out branch. The full count's own time was not measured.
- **14.** Two silence questions in a row in a hanging reftable repository: "Accept it". No change.
- **15.** A stash whose place in the graph is not known: "A note in the status bar". In the fix round.
- **16.** The snake-head idea (new): "Iteration 4". Owed to iteration 4, which still needs its own
  explanation and go (see below). It was built in the fix round after iteration 3 instead.
- **17.** Five stash reading details: a stopped stash read shows the refresh as stopped; a failed read
  shows no stashes; an unknown storage format means the files format; in a reftable repository the
  250 ms wait starts after the listing ends; a Git too old for a reftable repository shows Git's
  own text: "All five stand". No change.
- **18.** A catch-up always re-reads the status, and the folder list is handed to the watcher only when it
  changed: "Both stand". No change.
- **19.** The "automatic refresh is off" note during the catch-up after a lost watch: `3, "Refreshing" or
  something like that and refresh is off until the watch is back`. The wording changes in the fix
  round (something like "Refreshing" while the catch-up runs). Automatic refresh stays off, and the
  off note shows, until the watch is back. The exact wording and behaviour are confirmed when the
  fix round is explained; no final wording is set.
- **20.** The stray-file history: "Merge as usual" (answered earlier, see above). A known oddity of the
  history, nothing rewritten.

Not asked, and so working choices of the authors and not decisions: the stash record at rest uses
the Refresh origin; stash entries are kept whatever their parents; a CR at the end of a stash
message is stripped; the tests hard-fail without reftable support unless
`GITMEDUSSA_TEST_NO_REFTABLE=1`; oversize, links and FIFO handling are unchanged; a subtree rescan
on a listed folder costs a status read. The full list is in the roadmap outcome.

Still open and not asked: the threat model section stays a PROPOSAL until the end-of-milestone
security pass; only a hand test on a real Windows machine shows that Stop kills the real `git.exe`.

The snake-head idea (item 16) is a design idea, first owed to iteration 4 and built in the fix
round after iteration 3: snake heads with the tongue
out, from the logo, in place of the dotted hollow circle of the work-in-progress row. Its questions
(placement, size at row height, the one-column graph, stash rows, both platforms by eye) are in the
roadmap outcome.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

The answers touched these records:

- Item 1: [ADR-0067](0067-pick-the-watcher-by-measurement.md) and [ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md) (confirmed).
- Item 2: the GPUI pin, later changed by [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md).
- Items 3, 5, 6 and 18: [ADR-0084](0084-read-the-ignored-folder-list-when-ignore-rules-change.md) and [ADR-0085](0085-accept-the-watchers-known-limits.md).
- Items 10 and 14: [ADR-0086](0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md).
- Item 11: [ADR-0091](0091-reduce-refresh-memory-at-the-source.md).
- Items 12, 15 and 17: [ADR-0092](0092-find-stashes-in-reftable-repositories.md).
- Item 13: [ADR-0087](0087-count-ahead-and-behind-for-all-branches-with-a-fallback.md), replaced by [ADR-0097](0097-count-ahead-and-behind-in-batches.md).
- Item 19: [ADR-0066](0066-fall-back-when-a-folder-cannot-be-watched.md).
- Item 20: [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md).

## As built

The fix round's outcome is in [Fix round after iteration 3](../../project/iterations/fix-round-iteration-3.md).

## Related

- [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md).

Moved from the old decisions file: Decisions of 2026-12-09 (close-out), "The question rounds of the night of 2026-12-09". The [source map](source-map.md) lists where every part of that file went.
