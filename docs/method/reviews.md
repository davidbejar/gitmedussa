# Reviews

How every piece of work is checked before it reaches the iteration branch, what the checks have caught, and what has slipped past them. It is for a developer who wants to know whether a project written by AI agents can be trusted, and on what grounds. The honest answer is in the last sections: the checks catch a lot, the reports say what they did not catch, and a person still has to try the build.

## The rule

`CLAUDE.md`: "A second subagent that did not write the work reviews it before it is merged into the iteration branch. Sensitive code keeps the stricter rule above." The stricter rule is that Opus writes code that handles credentials, SSH keys, tokens or destructive Git operations, tests first, and a separate reviewer checks it. Every row of the plan tables in the [iteration reports](../project/iterations/index.md) names an author and a reviewer, each with model and effort.

The reviewer is a fresh session with its own brief. It has not seen the author's reasoning, only the branch. That is the point: an agent that reviews its own work shares its blind spots.

## What a reviewer is asked to check

The reports show what reviewers actually did. None of these is a checklist copied from a template; each is something that a report says was done.

- **The history, not only the result.** "From package 9 on, authors committed failing tests first (`Red:` commits) and reviewers checked the order from the history." ([iteration 2](../project/iterations/iteration-2.md), "Test-first slips".) A reviewer reads the commits in order to see that the failing test came first.
- **The tests themselves, by mutation.** A reviewer changes the code on purpose (a `>=` turned into `>`, a constant made huge, a branch removed) and runs the tests. If nothing fails, the tests do not pin that behaviour. The commit messages show the practice: "Test: pin the behaviours the review's surviving mutations changed", "Tests: kill surviving mutants of the ignored-folders read".
- **The author's claims.** In iteration 3 an author said that a new test fails under two named code changes. "The reviewer found that other tests catch them" ([iteration 3](../project/iterations/iteration-3.md), "Process slips", package C). The claim was wrong, the coverage was fine, and it was written down.
- **Independent measurement.** A reviewer measures instead of trusting the author's figure. In fix round 0.5.1 the allocation counts and the cache's worst case were measured by the reviewer, "(not by me)" in the record's words ([design decisions](../design/decisions.md#fix-round-051-allocation-trim-the-icons-and-the-panel-controls-as-built)).
- **The merge result.** CI runs on the branch, and the merge into the iteration branch is checked too; the reports list the cases where that was not done.
- **Decisions that are not the author's to make.** Review caught "working choices recorded as decisions in a decisions file" in iteration 3, twice in one package. Only the maintainer decides; an author records a choice as a choice.

## Review by the same model

An independent reviewer is not always a different model. In the plan tables of the reports, the first table with an "Author" and a "Reviewer" column on each of six pages (iterations 1 to 5 and fix round 0.4.1) has 74 rows. In 58 of them the reviewer is the same model as the author (efforts ignored); in 16 it is another: 13 times Opus reviewing Sonnet, once Sonnet reviewing Haiku and twice Haiku reviewing Sonnet. These are the plan tables, so they show the plan, as the reports say. They were counted by a short script that took the first model name in each of the two cells.

A reviewer that is a different session but the same model shares the model's blind spots, so such a review is not fully independent. This is one reason why the method also depends on checks that do not depend on any agent: mutation runs on the tests, CI on three systems, the benchmark with fixed limits, and the maintainer's hands on the build.

## CI and the benchmark as reviewers

Two other checks do not depend on any agent.

**CI** builds and tests on macOS (Apple Silicon), Windows x64 and Windows ARM64 on every pull request into `main` and on every push to an iteration or work branch. It runs formatting, `clippy` with warnings as errors, the whole test suite and the [orphan check](../development/testing.md#the-orphan-check). The project's rule is that CI is green on three platforms before a merge. The macOS jobs are also reproducible on the maintainer's Mac with [local CI](../development/local-ci.md).

**The benchmark** is a gate, not a report. Every iteration is measured on a synthetic repository of 100,000 commits against three limits, and a missed gate means the iteration is retried, at most three attempts ([Performance](../performance/gates.md)). The maintainer lifted two limits on 2026-12-10, in the open, in the record ([how an iteration runs](../project/iteration-process.md#speed-gates-and-the-benchmark)).

## What goes wrong, and what catches it

Each case below is in a report page, which is where to read the full story. The commit hashes are given only as support.

| What went wrong | What caught it | What was done | Where it is recorded |
|---|---|---|---|
| **Tests that did not pin an icon cache's edges.** Fix round 0.5.1 added a cache of icon shapes. | Review found that the cache's edges were not pinned. | Tests were added after review; the record lists four mutations that now each fail a test: `>=` changed to `>` on the full-generation test, a generation size of 100000, no move-back of a path found in the older generation, and no look in the older generation. | [Fix round 0.5.1](../project/iterations/fix-round-0-5-1.md), "Where the method was not kept" ("the tests of the cache's generations were added after review"); [design decisions](../design/decisions.md#fix-round-051-allocation-trim-the-icons-and-the-panel-controls-as-built) |
| **More surviving mutations, earlier.** The behaviours below come from the messages of three commits, not from the report text. | Mutation runs: "the review's surviving mutations" (`ef3a4d8b`, by Opus), "the surviving mutations" (`e6ddf80d`, by Sonnet) and a mutation pass over the ignored-folders read (`8a4a03bf`, by Sonnet). | Tests were added that each fail with their mutation. The behaviours: a catch-up that ended is not run again; a signal after a stop; the selected row keeps its place on screen when rows come between it and the top; a cap, a tie order, a trailing slash and a failed status run in the ignored-folders read. | [Iteration 3](../project/iterations/iteration-3.md): the fixes table (package G, "the ignored-folders mutants") and "Process slips" (package F: "the review pins were checked by mutation instead of by Red") |
| **A failure only Windows showed.** The finder key-hint test failed in the Windows CI run. | The Windows CI job. | The test was changed to read the key map, so that the Windows rule is tried on any host (`eebf00a4`). The Windows CI then found a real defect: the right-panel key did nothing on the welcome screen. It was fixed test first, with a Red commit "found by the Windows CI" (`2c3c3179`) and then the fix (`d077b35a`). | [Fix round 0.5.1](../project/iterations/fix-round-0-5-1.md), "Where the method was not kept" |
| **An allocation cost that grew.** One redraw of the graph in the wide layout cost 2,641 allocations in 0.5.0 and 2,715 before the trim job of fix round 0.5.1. The side panels had added 72, and the icon painter, which rebuilt its shapes on every frame, 257 even in 0.5.0. | An independent count of one full-window redraw with the allocation test `graph_alloc.rs` (the record's words). | A job cached the icon shapes: 2,459 after, with a cache of two generations of at most 128 paths. | [Design decisions](../design/decisions.md#fix-round-051-allocation-trim-the-icons-and-the-panel-controls-as-built); [Fix round 0.5.1](../project/iterations/fix-round-0-5-1.md) |
| **A change that made the first rows slower.** In iteration 3, package 8: "the first fix round raised the cost before the first row". | Review. | It "was sent back" in review (the report does not say by whom). | [Iteration 3](../project/iterations/iteration-3.md), "Process slips" |
| **A safety check that fired on the benchmark itself.** The benchmark script's personal-data check stopped both official runs of iteration 3 (exit code 12): it matched the machine's short host name inside the hardware model identifier. No personal data was in the files. | The script's own check, which "was too narrow in what it knew". | The maintainer chose "Keep run, fix check after". The check now ignores a name only inside the exact recorded model identifier, and stops the script whenever it cannot prove the files clean. | [Iteration 3](../project/iterations/iteration-3.md), "What happened around the run" |
| **A rule broken because a brief left it out.** "One author ran mockup JavaScript through `osascript -l JavaScript`." (The benchmark's run conditions say `osascript` "raises permission dialogs".) | The iteration's process notes record it; the page does not say who noticed. | "That broke a rule, and the cause was a brief that omitted the rule. The rule is now in every brief." | [Iteration 2](../project/iterations/iteration-2.md), "Process notes"; [how an iteration runs](../project/iteration-process.md#conditions-for-a-run) |
| **The main agent was wrong.** The report lists, under the main agent: a wrong statement to the maintainer that the subcommand allow-list "closes the whole class", and a wrong statement that bisect was in the roadmap list. In fix round 0.5.1 the orchestrator told the maintainer at the start of the round that only the left panel's edge was draggable: "That was wrong: 0.5.0 already had a draggable right edge and draggable graph column edges, hard to find." | The reports list them under the main agent's own entry. | Listed in the record. | [Iteration 3](../project/iterations/iteration-3.md), "Process slips"; [Fix round 0.5.1](../project/iterations/fix-round-0-5-1.md), "Where the method was not kept" |

## The sections where the method was not kept

The most unusual part of the record is that every outcome has a list of its own slips. The reports use the heading "Test-first slips", "Process slips" or "Where the method was not kept", and they list them as facts, without softening. A few, in the reports' words:

- **Tests after code.** Iteration 2: "Package 10: code before tests. The tests were then verified by mutation, and gaps were closed in a follow-up." Seven of its thirteen packages are on the list ([iteration 2](../project/iterations/iteration-2.md)). Iteration 3 lists sixteen packages, and separate entries for the main agent and the reviewers.
- **A commit that says less than it does.** Fix round 0.5.1: "Commit `7c40a6fb` is labelled `Test:` and carries a small production change."
- **Bounds set after the code.** Fix round 0.5.1: "The allocation bounds in `tests/graph_alloc.rs` were set from measurement after the code, not as a failing test first."
- **Merges not tested as merges.** Fix round after iteration 2: "Several final merge commits were not re-tested as merge results by their reviewers."
- **A rule not met on two merges.** Iteration 3: the rule "CI green on three platforms before a merge" was not met for the macOS job on two merge commits, because GitHub gave the macOS jobs no runner for a stretch of that day. The report says what was done instead (green Windows runs and full local checks on the Mac) and later corrects its own account of which commits had a macOS run.
- **A history rewrite.** Iteration 3: "The benchmark fix branch's history was rewritten and force-pushed once, on the main agent's instruction, before merge, to remove the machine's short host name from test examples and from one commit message. It was an unmerged work branch."
- **Agents cut off.** "A usage limit cut subagents mid-task twice. Earlier subagents could not be resumed after a restart, so fresh authors and reviewers took over with full briefs." ([iteration 3](../project/iterations/iteration-3.md).) "Stale test binaries after merges misled three subagents."

The reports leave the verdict to the maintainer: "The maintainer decides whether they stand."

## What review does not catch

- **How it looks and feels.** Capturing the screen needs the maintainer's explicit permission each time, and tests read back quads and layout, not pixels. The report of iteration 2 says: "What nobody has seen by eye". The report of fix round 0.5.1 says: "Nothing of this round was seen on a screen". The maintainer's trying of each build is the check for this, and the reports carry a checklist for it.
- **Anything on Windows beyond CI.** CI builds and tests there, and the maintainer tries builds in a Windows virtual machine when one is at hand. The reports list what was not tried; nothing of 0.5.1 has been tried on Windows beyond CI, except that the maintainer saw the dark title bar.
- **Defects in what nobody thought to test.** Mutation shows where a test is weak, not where one is missing. Real repositories on real machines will find more. The reports end with open points, and some have stayed open across iterations.
- **A flaky test that fails once.** The reports list flaky-test candidates, for example "a flaky test: `pause_remembers_a_real_change_for_resume`... failed once in a reviewer's full run under load and passed alone (25 of 25). Not investigated further." ([fix round 0.5.1](../project/iterations/fix-round-0-5-1.md), open point 12).

## Why this is worth it, and what it is not

Independent review costs tokens and time: in iteration 1 the reviewers' lines add up to about three quarters of the authors' ([overview](overview.md#what-it-costs-and-where-it-is-still-rough)). What it buys is that a defect has to get past a second reader that has no stake in the first one's choices, then past CI on three systems, then past a benchmark with fixed limits, then past a person who tries the build. Each layer misses things; the reports show which. The method does not claim that the code is free of defects. It claims that the record of how the code was made is open enough for you to judge.
