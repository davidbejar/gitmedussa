# ADR-0132: Round 0.6.2 moves GPUI to its new repository and upgrades the dependencies

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-29 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | Round 0.6.2 |

This record gives the second round on iteration 6 its version and lists what is in it. The round changes no behaviour and adopts nothing new from GPUI. The decisions are the maintainer's.

## Context

Version 0.6.1 was released on 2026-12-29: pull request 38 was merged as `d60fe50f` and tagged `v0.6.1`, by the maintainer's word "Yes, release 0.6.1 now".

The product takes GPUI from the zed repository at one pinned commit, `0b8d056a5f11bb26f25ab3370523102612b20d84` ([ADR-0040](0040-pin-gpui-to-one-zed-commit.md), [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md)). Facts checked on 2026-12-29:

- GPUI was extracted from the zed repository into [zed-industries/gpui](https://github.com/zed-industries/gpui) on 2026-12-09 (zed pull request 68052). The crates were split and renamed; for example the Metal renderer is now `crates/gpui_renderer_metal`.
- The released GPUI 0.3.0 (tag and crates.io, 2026-12-09) predates gpui pull request 728 (merged 2026-12-17, "gpui_platform_macos: Acquire Metal drawables off the main thread") and about 430 later commits.

## Options considered

For the GPUI target the maintainer chose "Pinned commit of main" over the released 0.3.0. For the other dependencies, the first choice was "Follow GPUI, report the rest", replaced the same day (decision 3). The other options offered in the question dialog are not recorded here.

## Decision

The second round on iteration 6 is **version 0.6.2**. It moves the product from its GPUI pin to a pinned commit of the new GPUI repository and upgrades the other dependencies. The maintainer's decisions of 2026-12-29, with the chosen option texts or words quoted:

1. **The round:** "0.6.2 after 0.6.1". A round of its own with only the dependency move, cut from `main` after pull request 38 was merged.
2. **The GPUI target:** "Pinned commit of main" (of zed-industries/gpui), not the released 0.3.0.
3. **The other dependencies:** first "Follow GPUI, report the rest". **Replaced** the same day by the maintainer's words: "I am ok upgrading all, and therefore this is a delicated operation that I would like to run on Opus with the appropiate level of effort". Then, for `md-5` and `windows-sys`, which are held at versions GPUI already brings (the comments in `crates/gitmedussa-core/Cargo.toml` say that no new crate comes with them): "Match GPUI for these two". So every direct dependency goes to its latest version, major versions included, except those two, which stay at whatever the new GPUI brings.
4. **The third window drawable:** "Yes, measure only". A probe after the pin move, with the results in the [research note](../../research/gpui-third-drawable.md); no patch and no upstream post.
5. **A benchmark on the new GPUI that fails a gate or is clearly worse than 0.6.1:** "Stop and report". The work stays on the round's branch, no pull request into `main` is opened, and the maintainer decides from the before and after figures.
6. **Pictures:** "Compare, retake what changed".
7. **Windows:** "CI only". Green Windows jobs are enough to release; faults found later go to the next round.
8. **Records:** "Inside the round's branch".
9. **What "clearly worse" means:** "Over 10 % worse on any": first rows, idle memory, or scroll-frame p95 or p99 more than 10 % worse than 0.6.1. The 0.6.1 figures are first rows 220 ms (worst), idle 80.1 MB (worst), scroll frames p95 10.1 ms and p99 15.5 ms. The third drawable level is read apart and does not trigger this alone.
10. **The recheck of the `gpui-rules` skill:** the maintainer questioned Sonnet for it ("are you sure sonnet won't mess things up?"), and it was moved to Opus at high effort with an Opus reviewer.
11. **Go:** "go", on 2026-12-29, after the packages were explained.

The packages, with their staffing, are on the page of [Round 0.6.2](../../project/iterations/round-0-6-2.md).

## Consequences

- The pin moves from a commit of the zed repository to a commit of zed-industries/gpui. Which commit is not chosen at the time of this record.
- The `gpui-rules` skill, which is checked against the pinned GPUI, is rechecked against the new pin.
- A release of 0.6.2 is made only on the maintainer's word ([ADR-0107](0107-release-by-pushing-a-version-tag.md)).

## As built

The round was built on 2026-12-29 and 2026-12-30 on the branch `iteration/6.2-gpui-move` and was merged into `main` by the maintainer on 2026-12-31 as pull request 39 (`99a1b986`). 0.6.2 was released the same day, tag `v0.6.2`. The workspace version is 0.6.2.

- **The pin** (`Cargo.toml`): `zed-industries/gpui` at `8033604e6b36262fd4548998ff5d0091d824ff37`, dated 2026-12-29, for `gpui` and `gpui_platform`, with GPUI's default features off.
- **The two held dependencies:** `md-5` 0.11.0 and `windows-sys` 0.61.2.
- **The lock file:** 634 packages before, 526 after.
- **The program file**, release build, from `d60fe50f` (0.6.1) to the round: macOS 8,882,768 to 6,667,024 bytes, Windows x64 12,399,104 to 8,370,176, Windows ARM64 10,685,440 to 7,132,160. The macOS figures are local builds on the maintainer's Mac, the Windows figures CI builds.
- **Added by the move:** the new GPUI takes the bounds asked for as the window's frame, so the product asks the system for the frame before the window opens (`crates/gitmedussa/src/window_frame.rs`).
- **The benchmark** (attempt 1, official, commit `4fcd30bf`): all three gates passed (first rows worst 228 ms, idle 94.0 MB, growth -4.1 %). Idle memory is **17 % above 0.6.1** as measured (94.0 against 80.1 MB, worst runs). Read apart from the window buffers it is lower (44.1 against 46.8 MB). The rise is a third window drawable, now held in every idle reading with a repository loaded.
- **Point 4** (the drawable): measured only, with no patch ([research note](../../research/gpui-third-drawable.md)).

**Decided by the maintainer during the round, 2026-12-30**, in conversation: "lets continue, we need to relook at the extra window buffer, open again a discussion in the right forum in github. 1, new parent label accepted for now, until I see it in manual test I assume is not deal breaker. 2. same for slightly narrower text. 3. screenshots open its window the way the product does. 4. no need retaking animations due to subtle changes only". The four numbered answers are about the pictures ([Round 0.6.2](../../project/iterations/round-0-6-2.md), "Pictures"). The request for a discussion replaces "no upstream post" of point 4. The maintainer then said "i assume all is good so you post upstream"; asked through the question dialog how to post it, after GPUI's rule against model-written replies was found, the maintainer chose "I post it myself".

**Answered by the maintainer on 2026-12-30, after the pull request was opened** (the numbers in the quoted words are those of the list put to them):

- To "Third drawable: keep it at about 94 MB idle, or try to limit it in the product. You said to continue and look at it again, so I continued on my reading of your stop rule; that reading is yours to confirm.": "1. is fine." The third drawable is accepted as it is for this round, and so is the main agent's reading that point 9's stop rule did not fire. The clause is not reworded.
- To "Three tabs idle: 121.7 MB against about 107 MB. It is not gated, but it is above the gate's 120 MB figure.": "2. it is fine."
- To "`md-5` 0.11.0: it is both GPUI's version and the latest; confirm it or go back to 0.10.6.": "5. I don't understand why this is even a question. What am I missing ? it meets the criteria we set at the start, right?" It does: upgrading all and matching GPUI both give 0.11.0, so `md-5` 0.11.0 stands and the question is closed. It arose from the main agent's brief being narrower than the maintainer's decision, not from any doubt about the result.
- On `windows-sys`: "windows-sys again not sure why this is a question, we agreed to keep gpui dependencies as they are, and only challenging up those that are not from gpui." It stays at 0.61.2, the version GPUI uses, and the question is closed. It arose from the main agent listing it, not from any doubt. A second `windows-sys`, 0.101.0, is in the Windows test build only.
- On the Rust edition (this workspace on 2021, GPUI on 2024): "Rust edition 2024 for 0.7.0." The move is decided for version 0.7.0 and is not part of this round.

**Still open:** whether to limit the third drawable later. "1. is fine." does not decide that it is never limited; the maintainer's words "we need to relook at the extra window buffer" and the upstream discussion, which they post themselves, still stand.

## Later: the shaders (2026-12-31)

The round kept `runtime_shaders` on macOS and left open whether to take shaders compiled ahead of time. On 2026-12-31 both builds were [compared](../../benchmarks/shaders-comparison.md), and the maintainer answered: "1. keep runtime shaders and close open point. I don't see it worth." So `runtime_shaders` stays; the cold start was not measured.

## Later: the open questions (2027-01-01)

The maintainer answered the questions of the round's outcome that were still open. The questions, the answers and what follows from them are on the page of [Round 0.6.2](../../project/iterations/round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer). Some of them set rules for later rounds: a benchmark against the previous version is read with a same-day baseline and medians (question 10; point 9 above was the rule of this round and is not reworded), a fresh release of a dependency is taken only after its diff is read (question 15), and the interface tests' window context is rechecked at each move of the GPUI pin (question 21). The upstream post is still owed by the maintainer, and the screenshot comparison is owed in 0.7.0.

## Related

- Amends [ADR-0040: Pin GPUI to one Zed commit](0040-pin-gpui-to-one-zed-commit.md) (the pin is a commit of zed-industries/gpui)
- Amends [ADR-0098: Move the GPUI pin past the display-sleep fix](0098-move-the-gpui-pin-past-the-display-sleep-fix.md) (the pinned commit; the asynchronous window open stands)
- [ADR-0099: Measure the third window drawable later, and ask upstream first](0099-postpone-the-third-window-drawable.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1](0130-fix-round-0-6-1-and-its-scope.md)
- [Round 0.6.2](../../project/iterations/round-0-6-2.md)

Source: the maintainer's answers in the question dialog and words in conversation of 2026-12-29, as the orchestrator relayed them; and the maintainer's words and dialog answer of 2026-12-30, relayed the same way. The maintainer's words of 2026-12-31 on the shaders, relayed the same way. The maintainer's answers of 2027-01-01 in the question dialog, relayed the same way.
