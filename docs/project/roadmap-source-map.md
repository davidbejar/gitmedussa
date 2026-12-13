# Source map of the old roadmap

Where every part of the old `docs/roadmap.md` (2,948 lines in the version at commit `b7081267`) went when it was split. It is for anyone who has an old link, a quote or a line number and wants to find the text. Nothing was removed: the lines were moved whole, headings were re-levelled, and relative links were re-pointed to the new place.

The old address `docs/roadmap.md` still exists as a short page that carries every old section name, so old links and anchors still resolve.

| Old lines | Old section | New place | Note |
|---|---|---|---|
| 1 to 2 | Title "Roadmap" | [Roadmap](roadmap.md) | The new roadmap has the same title. |
| 3 to 10 | Opening: date, the words PROPOSAL and TO VERIFY | [Open points and proposals](open-points.md#how-the-plan-speaks) | The words are explained where the tables that use them are. |
| 12 to 33 | Milestones | [Roadmap](roadmap.md#milestones) | Verbatim, with the milestone table. |
| 35 to 88 | How an iteration runs, with "The end-of-iteration report" | [How an iteration runs](iteration-process.md#how-an-iteration-runs) | Verbatim. |
| 90 to 141 | Speed gates and the benchmark, "Three attempts", "Conditions for a run" | [Speed gates](iteration-process.md#speed-gates-and-the-benchmark) | Verbatim. A short version is in the [roadmap](roadmap.md#the-gates-in-brief). |
| 142 | Heading "Milestone 1, iteration by iteration" | [List of iterations](iterations/index.md) | The heading had no text of its own; the index takes its place. |
| 144 to 184 | Iteration 0: foundations | [Iteration 0](iterations/iteration-0.md) | Plan. |
| 185 to 217 | Iteration 0 outcome | [Iteration 0](iterations/iteration-0.md#iteration-0-outcome) | |
| 218 to 266 | Iteration 1: open a repository and the commit graph | [Iteration 1](iterations/iteration-1.md) | Plan. |
| 267 to 322 | Iteration 1 outcome | [Iteration 1](iterations/iteration-1.md#iteration-1-outcome) | |
| 323 to 391 | Iteration 2: commit details and the diff views | [Iteration 2](iterations/iteration-2.md) | Plan. |
| 392 to 626 | Iteration 2 outcome | [Iteration 2](iterations/iteration-2.md#iteration-2-outcome) | |
| 627 to 775 | Iteration 2 fix round outcome | [Fix round after iteration 2](iterations/fix-round-iteration-2.md) | |
| 776 to 960 | Iteration 3: left panel, uncommitted changes, automatic refresh | [Iteration 3](iterations/iteration-3.md) | Plan. |
| 961 to 1527 | Iteration 3 outcome | [Iteration 3](iterations/iteration-3.md#iteration-3-outcome) | |
| 1528 to 1830 | Iteration 3 fix round outcome | [Fix round after iteration 3](iterations/fix-round-iteration-3.md) | |
| 1831 to 1922 | Iteration 4: search and filter, fuzzy finder, repository tabs | [Iteration 4](iterations/iteration-4.md) | Plan. |
| 1923 to 2008 | Iteration 4 outcome | [Iteration 4](iterations/iteration-4.md#iteration-4-outcome) | |
| 2009 to 2044 | Iteration 4 fix round (0.4.1) | [Fix round 0.4.1](iterations/fix-round-0-4-1.md) | Plan. |
| 2045 to 2167 | Iteration 4 fix round outcome | [Fix round 0.4.1](iterations/fix-round-0-4-1.md#iteration-4-fix-round-outcome) | |
| 2168 to 2233 | Iteration 5: file history and blame | [Iteration 5](iterations/iteration-5.md) | Plan. |
| 2234 to 2502 | Iteration 5 outcome | [Iteration 5](iterations/iteration-5.md#iteration-5-outcome) | Includes "Open points for the maintainer". |
| 2503 to 2540 | Fix round 0.5.1 | [Fix round 0.5.1](iterations/fix-round-0-5-1.md) | Plan. |
| 2541 to 2768 | Fix round 0.5.1 outcome | [Fix round 0.5.1](iterations/fix-round-0-5-1.md#fix-round-051-outcome) | Includes "Where the method was not kept". |
| 2769 to 2795 | After iteration 5: code review and documentation | [After iteration 5](iterations/code-review-and-documentation.md) | Not a round's report, so it has its own page. |
| 2796 to 2805 | Documentation push (version 0.5.1, no new version) | [After iteration 5](iterations/code-review-and-documentation.md#documentation-push-version-051-no-new-version) | Same page. |
| 2806 to 2824 | Milestones 2 to 4 | [Roadmap](roadmap.md#milestones-2-to-4) | Verbatim: these are plan, not a report. |
| 2825 to 2835 | Known risks carried in | [Roadmap](roadmap.md#known-risks-carried-in) | Verbatim. |
| 2836 to 2948 | Open points and proposals | [Open points and proposals](open-points.md#open-points-and-proposals) | Verbatim, all tables. |

## How the check was made

A script compared the old file, as committed at `b7081267`, with the new pages. For every non-blank line of the old file it normalised the text (heading marks removed, white space collapsed, link targets replaced by a placeholder, because targets were re-pointed) and counted it. Every count was then required to be present in the new pages `roadmap.md`, `iteration-process.md`, `open-points.md` and the pages of `iterations/` (the index excluded). Of 2,540 non-blank lines, 2,539 matched. The one line that did not is the heading "Milestone 1, iteration by iteration" (old line 142), which had no text of its own and is replaced by the [list of iterations](iterations/index.md). Re-levelling the headings and re-pointing the links are the only changes made to the moved text; the added text is a lead-in sentence and a pointer note at the top of each page.
