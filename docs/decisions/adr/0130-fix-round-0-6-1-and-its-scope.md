# ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | Fix round 0.6.1 |

This record gives the fix round of iteration 6 its version and lists what is in it. The decisions are the maintainer's. The round was decided on 2026-12-21 and built after his go; see "As built".

## Context

Version 0.6.0 (iteration 6) was released on 2026-12-16. The maintainer tried it by hand on that day and found faults and gaps, and on 2026-12-21 he answered the questions that iteration 6's outcome report had left open ([Iteration 6](../../project/iterations/iteration-6.md)). The pattern of [ADR-0106](0106-version-the-product-from-0-4-0.md) gives an iteration's fix round the version `0.<iteration>.<n>`, so this round is 0.6.1.

## Options considered

The record names no alternatives for the version. For the two faults new in 0.6.0, the maintainer's first word of 2026-12-16 was "fix them in 0.6.1 or 0.7.0"; on 2026-12-21 he chose 0.6.1 ("Yes, in 0.6.1").

## Decision

The fix round of iteration 6 is **version 0.6.1**. Its scope:

1. **A right-click menu on a commit row** with Hide and Solo for the branches at that commit ([DES-0157](../design/0157-right-click-menu-on-a-commit-row.md)). Decided 2026-12-16: "ok, put this then into 0.6.1 fixes round".
2. **A commit with no branch in the details panel**: a dimmed eye and viewfinder with a tooltip ([DES-0158](../design/0158-details-panel-commit-with-no-branch.md)).
3. **Two faults new in 0.6.0**: the column line drawn through the summary of the "Uncommitted changes" row in the wide layout, and the faint closed-eye icon on a hidden branch's row in the branches panel. This settles the "0.6.1 or 0.7.0" question of 2026-12-16.
4. **Cut labels in the Branch/tag column**: a long name is cut in the middle ([DES-0159](../design/0159-cut-long-labels-in-the-middle.md)).
5. **The "Co-authors" label** in the details panel wraps into "Co-" and "authors": fixed.
6. **Stash snake heads over the dashed line** of the "Uncommitted changes" row in the one-column graph: fixed. Whether this fault is older than 0.6.0 is not settled.
7. **Two older faults**: the ahead and behind counts are clipped at the branches panel's right edge, and the fuzzy finder lists stashes under "BRANCHES".
8. **The status bar's commit count** while branches are hidden ([DES-0160](../design/0160-status-bar-count-shown-of-total.md)). It was an open question of iteration 6; the maintainer moved it into 0.6.1.
9. **The benchmark method**: the 300-second scroll launch kept and five 90-second launches added, with the median of the five for frame timing ([ADR-0131](0131-benchmark-with-several-scroll-launches-and-the-median.md)).
10. **The screenshot rig and the guide pictures.** The rig's `narrow-edge` command fails on a real window, because its events are sent at once; it is fixed as part of retaking the pictures. The `screenshot_scenes` test fails in release builds (13 of 17 scenes, "timed out waiting for the rows") and passes in debug; it gets a short, bounded look, and stays recorded as open if the cause is not found quickly. The guide pictures are retaken after the interface changes. The maintainer gave permission for this retake on 2026-12-21: the application window only, with the start of the status-bar path redacted ([ADR-0105](0105-redact-the-start-of-the-path-in-published-screenshots.md)).
11. **Idle memory**, about 2.5 MB higher on 2026-12-16 than on 2026-12-15: not investigated unless it is seen again.
12. **The other open questions** of iteration 6's outcome move to the interview of iteration 7 (version 0.7.0). None of them is answered by this record.

## Consequences

Until the round was built, the workspace version in `Cargo.toml` was still 0.6.0 (it is 0.6.1 now). A release is made only on the maintainer's word for 0.6.1 ([ADR-0107](0107-release-by-pushing-a-version-tag.md)). Until then the two faults of item 3 stay listed as known issues in [Limits and known issues](../../guide/limits.md), marked "to be fixed in 0.6.1" (they were removed when the round was built).

## As built

The round was built on 2026-12-21 on the branch `iteration/6.1-fixes` and was merged into `main` on 2026-12-29 as pull request 38 (`d60fe50f`). 0.6.1 was released the same day, tag `v0.6.1`. The workspace version is 0.6.1. Items 1 to 8 are built (packages P1 to P5; [DES-0157](../design/0157-right-click-menu-on-a-commit-row.md) to [DES-0160](../design/0160-status-bar-count-shown-of-total.md) have their "As built" notes), item 9 by package P6 ([ADR-0131](0131-benchmark-with-several-scroll-launches-and-the-median.md)), item 10 below, and the official benchmark of the round passed all three gates. Item 11 was not investigated, as decided. Item 12 was not touched. What each package was, who built and reviewed it, the benchmark and the open questions are in the outcome of [Fix round 0.6.1](../../project/iterations/fix-round-0-6-1.md).

The "Consequences" above describe the state before the round; the two faults of item 3 are fixed and removed from the known issues in [Limits and known issues](../../guide/limits.md).

**Item 10, the rig and the release-build test (package P7a, built and reviewed 2026-12-21).** The decision above gave the cause of the `narrow-edge` failure as "its events are sent at once" and left the release failure open; both statements were wrong or unknown, and the record is not rewritten. What was found: a real window hit-tests a pointer event against the last frame it drew, and draws only at the display's next tick, while the test platform draws at the end of every update. The commands before `narrow-edge` (`left off`, `file 0`, `scroll-row 0`) had changed the window without a frame, so the press landed on the old frame and clicked a row. The fix is in the example only: `narrow-edge` waits 250 ms before its first event and 100 ms after each, on the executor's clock, and every other command still runs in one turn. The release failure is explained: GPUI records `debug_selector` only in debug builds (`any(test, all(debug_assertions, feature = "test-support"))`), so `debug_bounds` is `None` in a release build and the scenes test timed out waiting for the rows. The window tests of `screenshot_scenes` are ignored in release builds, with that reason; they are run in the debug profile, as CI does.

## Related

- [ADR-0106: Version the product: `0.<iteration>.0`, one source in `Cargo.toml`](0106-version-the-product-from-0-4-0.md)
- [ADR-0126: The first further feature iteration of milestone 1 is version 0.6.0; 1.0.0 comes after the reviews](0126-number-the-first-further-feature-iteration-0-6-0.md)
- [ADR-0127: The second further feature iteration of milestone 1 is version 0.7.0](0127-number-the-second-further-feature-iteration-0-7-0.md)
- [ADR-0131: A benchmark run makes several scroll launches and reports the median](0131-benchmark-with-several-scroll-launches-and-the-median.md)
- [Fix round 0.6.1](../../project/iterations/fix-round-0-6-1.md)

Source: the maintainer's words of 2026-12-16, written in the "Decided after the report" section of [Iteration 6](../../project/iterations/iteration-6.md), and his answers of 2026-12-21 given to the orchestrator in conversation and in the question dialog, as the orchestrator relayed them.
