# ADR-0097: Count ahead and behind in batches, with a 3-second safety net and a cache

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Fix round after iteration 3 (0.3.1) |

This record counts ahead and behind in batches, with up to four Git processes, a cache keyed by the two tips, and a 3-second safety net, and tries again on the next refresh after a fallback.

## Context

The earlier rule counted every branch and fell back to the checked-out branch for the session after 500 ms ([ADR-0087](0087-count-ahead-and-behind-for-all-branches-with-a-fallback.md)). On the refs data set with 400 tracking branches the budget ran out: the step took 539.7 ms in checked-out-only mode and the full count was cut (item 13 of [ADR-0096](0096-answer-iteration-3s-open-questions.md), which also notes that the full count's own time was not measured). These are the maintainer's answers in the question dialog after that item.

## Options considered

The chosen options are quoted, with "(Recommended)" where the maintainer took the recommended one; the other options offered are not recorded.

## Decision

Answered by the maintainer in the question dialog, after item 13 of 2026-12-09 ("Ahead and behind
falling back at 400 tracking branches"). Each is recorded with the chosen option, verbatim. They
replace item 29 of the earlier packages, which stays above as it was.

- **1.** How to count: "Batches, parallel, cache". The counts are made in batches: the checked-out
  branch first, then the rows in view, then the rest. Up to four Git processes run at once. The
  counts are cached by the two commit ids (the branch tip and the upstream tip), so a refresh
  counts again only what moved.
- **2.** Count limit: "3 second safety net (Recommended)". The 500 ms rule is replaced. A budget of 3 s
  covers the whole batched count: past it, the running batches are stopped, nothing more
  starts, the counts already in stay, and the checked-out branch is counted alone.
- **3.** Fallback: "Retry on the next refresh (Recommended)". A repository whose count fell back is not
  kept on the checked-out branch for the session: each later refresh tries the batched count
  again, and the counts already cached are kept, so repeated attempts go further.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- A refresh counts again only branches whose tips moved.
- The first counts come from the checked-out branch and the rows in view.
- See As built for the limits of the build.

## As built

Not asked, and so working choices of the build (package 6b of the fix round), not decisions:

- 25 branches per batch, from measurements on the 100,000-commit data set with 400 tracking
  branches: smaller batches pay process start-up, larger ones delay the first counts.
- The engine's bounds for one batch run: at most 64 ref names and 8 KiB of names.
- The cache: at most 4096 pairs (about 230 KB); after each listing it keeps only that listing's
  pairs, and past the bound new pairs are not stored. It is kept in memory per open repository
  and dropped on close. Counts are stored only when the batch run itself showed both tips as the
  listing did.
- Before the list has been laid out, its first 40 rows count as the rows in view.
- A branch whose name is not UTF-8, is not a valid ref name, or does not fit in one run is shown
  without counts and never goes to Git.

Known limits of the build, not decisions: a branch whose upstream lies outside `refs/heads` and
`refs/remotes` (a fetch refspec that maps elsewhere) is never cached, because the listing does not
give that tip and neither the listing nor the batch run is widened for it; and past 4,096 pairs
(more than about 4,000 branches tracking a remote branch) new pairs are not cached. In both cases
an unmoved branch shows no counts on a refresh until its batch is in again. Git reads each name of
a batch run, and the one name of the single-branch count, as a pattern that also matches the refs
below it, so a repository with many refs below a branch name makes one run list and count each of
them, and none of those lines is kept. The 3 s safety net bounds that work for the batch runs.
The count of the checked-out branch alone (`Run::TrackingOf`), which also runs after the net has
run out, has no budget: the end of the budget does not stop it (`run` in
`crates/gitmedussa-core/src/panel/tracking.rs`). Only the number of refs below that one branch
name bounds it. Corrected on 2026-12-10: the sentence before said that only the net bounds that
work.

Code: [`crates/gitmedussa-core/src/panel/tracking.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/tracking.rs) and [`crates/gitmedussa-core/src/panel/tracking`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/panel/tracking). See [The Git process](../../architecture/git-process.md).

## Related

- Supersedes [ADR-0087](0087-count-ahead-and-behind-for-all-branches-with-a-fallback.md); [ADR-0096](0096-answer-iteration-3s-open-questions.md).

Moved from the old decisions file: Decisions of 2026-12-10 (ahead and behind). The [source map](source-map.md) lists where every part of that file went.
