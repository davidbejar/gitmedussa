# How an iteration runs, and the speed gates

This page is the working plan of every iteration (the steps from the explanation to the pull request) and the speed gates each iteration is measured against. It is for anyone who wants the exact rules; the [roadmap](roadmap.md) has the short version. The text is the original of the roadmap written on 2026-12-03 and amended since, kept whole.

## How an iteration runs

Milestone 1 was built in six feature iterations (0 to 5). On 2026-12-13 the maintainer added further
feature iterations, their number not yet decided
([ADR-0125](../decisions/adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)).
They are followed by one or more iterations of code review and documentation. An iteration is one
whole feature, not a thin slice. Inside it the work is still cut into small chunks, so that several
subagents can work at once, each with the model and reasoning effort that suits its chunk.

1. **Explain.** The main agent explains the iteration's work packages: what each is for, how it
   will be built, and which model and effort its subagent gets. The maintainer asks questions. A
   question about starting is not a go.
2. **Go.** The maintainer gives an explicit go. One go covers one whole iteration as explained, and
   nothing beyond it.
3. **Iteration branch.** The main agent cuts `iteration/<n>-<short-name>` from main, for example
   `iteration/0-foundations`.
4. **Parallel work.** Subagents work on small branches off the iteration branch, each in its own git
   worktree, so that two of them never share one checkout. Work that depends on other work waits.
   The convention is in [parallel work](../development/parallel-work.md).
5. **Independent review.** Every piece of work is reviewed by a second subagent that did not write
   it. Sensitive code (credentials, SSH keys, tokens, destructive Git operations) keeps the stricter
   rule: Opus writes it, tests first, and a separate reviewer checks it.
6. **Merge into the iteration branch.** A subagent merges reviewed work into the iteration branch.
   Nothing is merged into main at this stage.
7. **Park and continue.** The main agent works independently for long periods. It does not stop to
   ask while other work can go on: it takes the conservative choice, or leaves that piece, and lists
   the question or assumption for the end-of-iteration report. It stops only for something risky or
   irreversible, or when nothing else can move.
8. **Installers.** Every iteration ends with a runnable application on both systems, built by CI as
   installers: a `.dmg` for macOS and a Windows installer for x64 and for ARM64. They are unsigned.
9. **Benchmark.** The main agent runs the benchmark on the maintainer's Mac (see the next section)
   and the figures are recorded in the repository.
10. **One pull request.** The maintainer gets one pull request from the iteration branch into main,
    with the report below and builds to try. The maintainer merges it, and starts the next iteration
    with an explicit instruction.
11. **Version and release.** An iteration ends with a version. The maintainer's examples are:
    iteration 4 is 0.4.0, its fix round 0.4.1, and milestone 1 will be 1.0.0. The pattern
    `0.<iteration>.0` and `0.<iteration>.<n>` is a reading of them, not a separate decision. The
    version lives in `Cargo.toml`; setting it before the pull request is the working reading of this
    plan, not a separate decision. After the maintainer has merged the pull request, a release is
    made only on the maintainer's explicit word for that version (for example when the maintainer
    says to release 0.4.1): a subagent pushes the tag `v<version>`, and a CI workflow checks it and
    publishes the GitHub release with the three installers. The decision is in the
    [architecture decisions](../decisions/adr/0107-release-by-pushing-a-version-tag.md).

### The end-of-iteration report

The pull request description carries:

- a summary of what was built;
- a demo checklist for the maintainer, for the Mac and for Windows;
- the installers, with where to download them;
- the benchmark figures against the gates, and against the previous iteration;
- the parked questions and assumptions, each with the choice that was taken;
- a table of the subagents used: task, model, effort, tokens and duration, since this repository
  shows how the work is done.

## Speed gates and the benchmark

Speed outranks everything else in this project, so each iteration is measured against fixed gates.
They are the probe pass marks of [2026-11-30](../decisions/adr/0029-gate-each-iteration-on-three-speed-figures.md) that the maintainer kept.
The data is the synthetic 100,000-commit repository, on the maintainer's Mac.

| Gate | Limit |
|---|---|
| First rows drawn, warm start | under 350 ms |
| Idle memory | under 120 MB |
| Memory growth after five minutes of scrolling | under 10% |

The limits were 300 ms and 100 MB until 2026-12-10. The maintainer lifted them from iteration 4 on:
"Lift to 350 ms" and "Lift to 120 MB now", with the words "Probably for 100k repo, we should lift a
bit the gates, I am quite happy with the speed and memory footprint of the app so far." The growth
limit is unchanged. The figures of iterations 0 to 3 below were judged against the old limits and
stay as recorded. The first-rows gate is applied as before (the same figure is compared).

Frame timing is recorded and reported. A clear drop from the previous iteration is flagged in the
report, but it does not fail an iteration. The maintainer set the two frame-timing marks aside for
GPUI on 2026-12-02.

**Reading a run against the previous version** (decided by the maintainer on 2027-01-01, "Same-day baseline, medians", for rounds after
0.6.2). A round that could change performance runs a baseline of the previous version on the same day and compares the medians of the
two runs. The three gates do not change: they are applied to the round's own run as before, first rows and idle memory on the worst run.
This is a rule for the people and agents who run and report a round. The analysis script takes a run registered as the round's
baseline (`BASELINES` in `tools/bench/results_tables.py`) as the previous result of that round's run, and of no other; without one it
compares with the latest earlier official result of the same machine that is neither a baseline nor a run made to compare two builds
([the method](../performance/method.md)).

From fix round 0.6.1 ([ADR-0131](../decisions/adr/0131-benchmark-with-several-scroll-launches-and-the-median.md)) the frame timing
comes from several launches, because one launch varies from run to run by more than the effects being measured. A run keeps its one
scroll launch of 300 seconds, which alone decides the memory growth gate (samples at 15 s and 285 s), and adds five scroll launches of
90 seconds under their own plan name, `scroll-frames`. The report gives each frame figure (median, p95, p99, longest and the share of
slow frames) as the **median of the five launches**, with the lowest and the highest beside it, and says "median of n of 5" and marks
the figure incomplete when a launch is missing or does not count; the 300-second launch's own frame figures stay in the report under
their own name, so that older and newer runs can still be compared like for like (but not across the GPUI move of 0.6.2: the maintainer decided on 2027-01-01 that the scroll-frame series starts again there). Frame timing is still flagged, not a gate: no gate,
verdict or official flag depends on the five launches. The first median of five has no like-for-like figure before it, since the
official figures of 0.6.0 come from one 300-second launch. The five launches add about 8 minutes to a run.

From iteration 5 the benchmark also records, without a gate, five figures of the file history and the blame
(decision 13 of 2026-12-11): the time to the first history entry, to the full history list, to the first blame
result and to the complete blame, and the idle memory with the history open. They are read on the dataset's long
file (`src/graph/layout.rs`, 2,040 commits, one rename) and described in the
[benchmark document](../benchmarks/README.md#file-history-and-blame-recorded-not-gated). The three gates above stay
the only gates, and the three-attempt rule is unchanged.

From iteration 6 the benchmark records, also without a gate, the time of a hide, of a solo and of "Show all" of one branch, the idle
memory while branches are hidden, and the time of one full lane-colour lookup of the blamed commits on the history launch. They are
described in the [benchmark document](../benchmarks/README.md#hide-solo-and-show-all-recorded-not-gated).

There are no timing checks in CI. CI builds and tests. The main agent itself runs one benchmark
script on the Mac at the end of each iteration, and the figures are committed to the repository
(PROPOSAL: under `docs/benchmarks/`; settled in iteration 0, package f).

### Three attempts

If a gate is missed, the iteration is retried. Each attempt's figures and what was tried are
recorded. After three failed attempts the figures for that iteration become recorded, not gated, and
the maintainer decides what to do.

### Conditions for a run

A run is one pass of the benchmark script: the gate launches, the 300-second scroll launch, the five 90-second scroll launches
for the frame timing, and the recorded measurements. Each launch is made under these conditions.

- It runs as soon as the iteration's work is done.
- The machine is kept awake with `caffeinate`, display included, so the screen does not lock by
  itself.
- The Mac is on mains power.
- No builds run at the same time.
- Nothing uses `osascript`: it raises permission dialogs.

GPUI stops drawing when the window is not visible, which includes a locked screen (see
[spikes/probe-gpui/NOTES.md](https://github.com/davidbejar/gitmedussa/blob/main/spikes/probe-gpui/NOTES.md)). If the screen is locked anyway, or the
Mac is on battery, the run waits and the report says so.

