# Decision records

Every decision about gitMedussa, one numbered record per decision, in two collections. For engineers and designers who want to know what was decided, when, by whom and why.

There are 305 records:

- 137 [architecture and process records](#all-records) (ids `ADR-NNNN`): architecture, technology, performance, testing, releases, security, documentation and the working method. They are listed on this page.
- 168 [design records](design/index.md) (ids `DES-NNNN`): features, layout, graph, panels, diff, file history and blame, search, tabs, wording, theme and interaction. They have their own index.

Both collections use the same status words, the same sections and the same rule for ids. The rest of this page describes the architecture and process records; the [design index](design/index.md) describes its own.

## What a decision record is

A decision record (often called an ADR, architecture decision record) describes one decision: the problem it answered, the options that were on the table, what was chosen, and what followed from it. Records are numbered in the order the decisions were made: by date, then by their place in the old file they came from. On 2026-11-30 the rules from `CLAUDE.md` (ADR-0001 to ADR-0012) come before the entries of the old file. Later rules from `CLAUDE.md` and the roadmap sit beside the records of their day. One record breaks the file order: ADR-0073 (the file watcher, a row of the old "Decided" table) sits with the iteration 3 watcher records of 2026-12-06. ADR-0123 and ADR-0124, two open questions of fix round 0.5.1 recorded last, come after the documentation decisions of the same day.

A record's id and file name are permanent: a record is never renumbered, and an id is never reused, even if a record is withdrawn. A record is never rewritten to change its decision; a later decision gets a record of its own and points back.

## How to read a record

Each record starts with a small table of facts, then has the same sections:

| Section | What it tells you |
|---|---|
| Status | Whether the decision holds (see below). |
| Date | The day it was decided. For the rules in `CLAUDE.md`, and for entries of the old file that carry no date (most of its Open list), the day they first appear in the commit history; for a working choice that is marked "(first written down)", since the choice itself has no decision day. |
| Decided by | The maintainer, or a working choice of the orchestrator or a package author that the maintainer has not confirmed. |
| Area | Architecture, technology, performance, testing, release, security, process or documentation. |
| Applies from | The version or iteration from which the decision is in force. |
| Context | The problem and the forces, for a reader with no background. |
| Options considered | The alternatives and what spoke for and against each, as far as the sources record them. "The record names no alternatives" means none were written down. |
| Decision | What was decided, quoted from the maintainer's answer or the original record. |
| Consequences | What the decision made easy, what it costs, what it rules out, and measured effects. |
| As built | What the code does today, with links to the source on GitHub and to the architecture pages and implementation notes. |
| Related | The records it replaces, amends or depends on. |

The statuses:

- **Accepted**: the maintainer decided it, and it holds. A note in brackets may follow, for example the date it was confirmed.
- **Amended by ADR-NNNN**: the maintainer decided it, and a later record changed part of it. The rest holds.
- **Superseded by ADR-NNNN**: replaced by a later decision. The record stays, so the history can be read.
- **Working choice, not confirmed**: a choice made while the work went on, by the orchestrator or a package author, and in use. The maintainer has not confirmed it.
- **Open**: a question the maintainer has not decided, or has postponed.

The design records use the same words.

## How a new decision is recorded

1. The decision is the maintainer's. It is asked in the interview and answered in the question dialog ([ADR-0074](adr/0074-interview-through-the-question-dialog.md)). A choice made while work goes on, without the maintainer's answer, is recorded with the status "Working choice, not confirmed"; a question nobody has answered is recorded as Open.
2. Copy the [template](template.md) into `docs/decisions/adr/` with the next free number. Never reuse or change a number.
3. Fill every section from the sources. Do not invent options or reasons: where they were not recorded, say so.
4. When the decision replaces or changes an earlier one, change the earlier record's status to "Superseded by" or "Amended by" and link both ways.
5. Add the record to the tables below and to the nav in `mkdocs.yml`; `mkdocs build --strict` checks the links.

## Design decisions

The decisions about features, look and feel and user experience are the [design records](design/index.md), with ids `DES-NNNN`.

## Open points that are not records

Open points of an iteration that ask about a decision get a record with the status Open (for example ADR-0123 and ADR-0124, open points 10 and 11 of fix round 0.5.1). Open points about tests (a flaky test, a stand-in process left running, how strong a restart test is) are not decisions about the product: open points 12 to 14 of fix round 0.5.1 stay in the [fix round's report](../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051) and the [open points](../project/open-points.md). Open points 1 to 9 of that round concern the interface, which is the design side.

Other open or unsettled points that appear inside records and notes, and where they are tracked:

| Point | Where it is tracked |
|---|---|
| Showing signatures would start `gpg.program` | [Open points](../project/open-points.md) |
| Should focusing the search close the file history? | Asked on the [iteration 5 page](../project/iterations/iteration-5.md); decided on 2026-12-12 in [DES-0127](design/0127-search-closes-history.md) |
| Presizing buffers in the core | [Iteration 2 page](../project/iterations/iteration-2.md) |
| A white flash of the title bar on Windows (open the window with `show: false`) | [Windows title bar note](../architecture/notes/windows-title-bar.md) |
| Merge rows in a file's history (the maintainer may prefer none) | [File history runs note](../architecture/notes/file-history-runs.md) |

## Answers kept inside bundle records

Four records hold several answers of one interview under one title. Their answers, so that each can be found:

| Topic | Record |
|---|---|
| Ignore whitespace as Git's `-w` does; a new selection closes the diff; limits of word-level marks | [ADR-0060](adr/0060-diff-view-behaviour-of-iteration-2.md) |
| Item 30: the count of filtered (Git LFS) files that cannot be judged | [ADR-0090](adr/0090-accept-the-filtered-file-count-and-interface-deviations.md) |
| Items 33 to 35: the uncommitted-changes row, the left panel's differences from the mockup, the one-column graph beside a diff | [ADR-0090](adr/0090-accept-the-filtered-file-count-and-interface-deviations.md) |
| The third drawing buffer moved out of iteration 3 (later to iteration 5) | [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md) |
| Keep Retry on the error page | [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md) |
| The idle memory gate risk after refreshes | [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md) |
| The four commits with a stray file Windows cannot check out: merged as usual | [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md) |
| A fix round after iteration 3, and trying the product on Windows | [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md) |
| Exit code 12 of the benchmark script: keep the run, fix the check | [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md) |
| Leftover test processes stopped | [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md) |
| Item 1: the watcher pick rule and the native watcher | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |
| Item 2: moving the GPUI pin past the display-sleep fix | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md), then [ADR-0098](adr/0098-move-the-gpui-pin-past-the-display-sleep-fix.md) |
| Items 3 to 7 and 18: Git processes of a refresh, ignored-folder gaps, a stopped read of the ignored folders, "the repository is gone" | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |
| Items 8 to 10: the manual Refresh, the error page after a background refresh, the labels of a partial load | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |
| Item 11: smaller batches for the first load | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |
| Items 12, 15 and 17: stash details | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |
| Item 13: ahead and behind at 400 tracking branches | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md), then [ADR-0097](adr/0097-count-ahead-and-behind-in-batches.md) |
| Item 14: two silence questions in a row | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |
| Item 16: the snake-head idea, owed to iteration 4 | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |
| Item 19: the note during a catch-up after a lost watch | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |
| Item 20: the stray-file history | [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) |

## Implementation notes

Long notes on how a decision was built (the runs, the threads, the stop contracts, the measured costs) are not decisions. They live under [Implementation notes](../architecture/notes/index.md) and are linked from the records that rely on them.

## Where these records came from

Until 2026-12-13 the decisions lived in one file, `docs/architecture/decisions.md`, as dated entries and "as built" notes. That file began:

> Decisions agreed with the maintainer after the stack research ([docs/research/desktop-git-client-stack-options.md](../research/desktop-git-client-stack-options.md)). Design decisions are in [docs/design/decisions.md](../design/decisions.md).

Its "Open" list began "Waiting for the maintainer's confirmation:". The records ADR-0001 to ADR-0012, and parts of others, come from the standing rules in `CLAUDE.md`, which is still where every session reads them. The [source map](adr/source-map.md) lists where every heading and entry of the old file went, and the old file is now a short page with the same headings, so old links still land.

## All records

137 records, in the order the decisions were made.

| Id | Decision | Date | Status | Area |
|---|---|---|---|---|
| [ADR-0001](adr/0001-put-speed-first-then-the-interface-then-one-codebase.md) | Put speed and low memory first, the interface second, one codebase third | 2026-11-30 | Accepted | Architecture |
| [ADR-0002](adr/0002-design-for-100000-commits-and-hundreds-of-branches.md) | Design and test for 100,000 commits and hundreds of branches | 2026-11-30 | Amended | Performance |
| [ADR-0003](adr/0003-interview-the-maintainer-first.md) | Interview the maintainer before planning, and ask rather than assume | 2026-11-30 | Amended | Process |
| [ADR-0004](adr/0004-explain-the-work-then-wait-for-a-go.md) | Explain the work packages, then wait for an explicit go | 2026-11-30 | Amended | Process |
| [ADR-0005](adr/0005-the-main-session-orchestrates-subagents-make-changes.md) | The main session orchestrates; subagents make every change | 2026-11-30 | Accepted | Process |
| [ADR-0006](adr/0006-fit-each-subagent-to-its-task.md) | Fit each subagent's model and effort to its task; Opus writes sensitive code | 2026-11-30 | Accepted | Process |
| [ADR-0007](adr/0007-only-the-maintainer-merges-tags-and-publishes.md) | Only the maintainer merges into main, tags or publishes | 2026-11-30 | Amended | Release |
| [ADR-0008](adr/0008-name-every-subagents-model-and-effort.md) | Name every subagent's model and effort; Opus is the highest model | 2026-11-30 | Accepted | Process |
| [ADR-0009](adr/0009-develop-test-first.md) | Develop test-first | 2026-11-30 | Amended | Testing |
| [ADR-0010](adr/0010-research-design-architecture-then-roadmap.md) | Research, then design, then architecture, then the roadmap | 2026-11-30 | Accepted | Process |
| [ADR-0011](adr/0011-never-commit-to-main.md) | Never commit to main; every change reaches it through a pull request | 2026-11-30 | Accepted | Process |
| [ADR-0012](adr/0012-commits-name-the-model-that-made-them.md) | Commits name the model that made them | 2026-11-30 | Accepted | Process |
| [ADR-0013](adr/0013-write-the-core-in-rust.md) | Write the core in Rust | 2026-11-30 | Accepted | Technology |
| [ADR-0014](adr/0014-let-the-git-program-do-the-git-work.md) | Let the `git` program do the Git work | 2026-11-30 | Amended | Technology |
| [ADR-0015](adr/0015-use-the-git-installed-on-the-machine.md) | Use the Git installed on the machine and bundle none | 2026-11-30 | Accepted | Technology |
| [ADR-0016](adr/0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md) | Support Apple Silicon Macs and Windows on x64 and ARM64 | 2026-11-30 | Accepted | Technology |
| [ADR-0017](adr/0017-publish-unsigned-builds.md) | Publish unsigned builds | 2026-11-30 | Accepted | Release |
| [ADR-0018](adr/0018-screen-reader-support-is-not-a-goal.md) | Screen-reader support is not a goal | 2026-11-30 | Accepted | Architecture |
| [ADR-0019](adr/0019-choose-the-ui-toolkit-by-measured-probes.md) | Choose the UI toolkit by measuring GPUI and Slint probes against fixed pass marks | 2026-11-30 | Accepted | Technology |
| [ADR-0020](adr/0020-keep-probe-code-as-frozen-reference.md) | Keep probe code under `spikes/` as frozen reference | 2026-11-30 | Accepted | Process |
| [ADR-0021](adr/0021-allow-untested-interface-code-in-probes-only.md) | Allow untested interface code in probes, and only there | 2026-11-30 | Accepted | Testing |
| [ADR-0022](adr/0022-use-gpui-for-the-interface.md) | Use GPUI for the interface | 2026-12-02 | Accepted | Technology |
| [ADR-0023](adr/0023-read-through-long-lived-git-processes.md) | Read through long-lived `git` processes; start `git` for each write | 2026-12-03 | Amended | Architecture |
| [ADR-0024](adr/0024-build-milestone-1-as-a-read-only-viewer.md) | Build in four milestones, starting with a read-only viewer | 2026-12-03 | Amended | Process |
| [ADR-0025](adr/0025-run-each-iteration-on-its-own-branch.md) | Run each iteration on its own branch, with one go and one pull request | 2026-12-03 | Accepted | Process |
| [ADR-0026](adr/0026-review-every-piece-of-work-independently.md) | Review every piece of work independently before it is merged | 2026-12-03 | Accepted | Process |
| [ADR-0027](adr/0027-park-questions-and-continue.md) | Park open questions and continue | 2026-12-03 | Accepted | Process |
| [ADR-0028](adr/0028-ship-installers-from-every-iteration.md) | Ship installers for both systems from every iteration | 2026-12-03 | Accepted | Release |
| [ADR-0029](adr/0029-gate-each-iteration-on-three-speed-figures.md) | Gate each iteration on three speed figures, measured on the maintainer's Mac | 2026-12-03 | Amended | Performance |
| [ADR-0030](adr/0030-trial-gpui-component-before-adopting-it.md) | Trial `gpui-component` before adopting it | 2026-12-03 | Accepted | Technology |
| [ADR-0031](adr/0031-leave-syntax-colouring-out-of-milestone-1.md) | Leave syntax colouring in diffs out of milestone 1 | 2026-12-03 | Accepted | Performance |
| [ADR-0032](adr/0032-give-agents-rust-analyzer-and-gpui-skills.md) | Give the agents rust-analyzer, the GPUI test skill and a project GPUI rules skill | 2026-12-03 | Accepted | Process |
| [ADR-0033](adr/0033-record-benchmark-results-in-the-repository.md) | Record benchmark results in the repository | 2026-12-03 | Accepted | Performance |
| [ADR-0034](adr/0034-work-in-parallel-in-separate-worktrees.md) | Work in parallel in separate worktrees, at most two builds at once | 2026-12-03 | Accepted | Process |
| [ADR-0035](adr/0035-split-the-code-into-a-core-and-an-application-crate.md) | Split the code into a core crate and an application crate | 2026-12-03 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0036](adr/0036-use-the-bundle-identifier-io-github-davidbejar-gitmedussa.md) | Use the macOS bundle identifier `io.github.davidbejar.gitmedussa` | 2026-12-03 (first written down) | Working choice, not confirmed | Release |
| [ADR-0037](adr/0037-build-windows-installers-with-inno-setup.md) | Build the Windows installers with Inno Setup 6 | 2026-12-03 (first written down) | Working choice, not confirmed | Release |
| [ADR-0038](adr/0038-abort-on-panic-in-release-builds.md) | Abort on panic in release builds | 2026-12-03 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0039](adr/0039-build-the-ui-parts-ourselves-on-gpui.md) | Build the UI parts ourselves on GPUI; do not adopt `gpui-component` | 2026-12-04 | Accepted | Technology |
| [ADR-0040](adr/0040-pin-gpui-to-one-zed-commit.md) | Pin GPUI to one Zed commit | 2026-12-04 | Amended | Technology |
| [ADR-0041](adr/0041-never-write-into-a-repository-in-milestone-1.md) | Never write into a repository in milestone 1 | 2026-12-04 | Accepted | Architecture |
| [ADR-0042](adr/0042-build-the-long-lived-git-process-in-iteration-2.md) | Build the long-lived `git` process in iteration 2, with its first user | 2026-12-04 | Accepted | Architecture |
| [ADR-0043](adr/0043-allow-untested-code-the-test-platform-cannot-observe.md) | Allow untested code only where GPUI's test platform cannot observe it | 2026-12-04 | Accepted | Testing |
| [ADR-0044](adr/0044-compute-line-diffs-in-rust.md) | Compute line diffs in Rust; Git only lists files and hands over contents | 2026-12-04 | Accepted | Architecture |
| [ADR-0045](adr/0045-never-run-external-diff-programs-or-textconv.md) | Never run external diff programs or textconv filters | 2026-12-04 | Accepted | Security |
| [ADR-0046](adr/0046-serve-file-contents-through-one-cat-file-per-repository.md) | Serve file contents through one `git cat-file --batch` per open repository | 2026-12-04 | Accepted | Architecture |
| [ADR-0047](adr/0047-compare-a-merge-commit-with-its-first-parent.md) | Compare a merge commit with its first parent | 2026-12-04 | Accepted | Architecture |
| [ADR-0048](adr/0048-do-not-load-very-large-diffs-until-asked.md) | Do not load very large diffs until the user asks | 2026-12-04 | Accepted | Performance |
| [ADR-0049](adr/0049-compute-a-binary-files-md5-only-on-request.md) | Compute a binary file's MD5 only on request | 2026-12-04 | Accepted | Performance |
| [ADR-0050](adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md) | Switch the graph to a compact layout below 734 px | 2026-12-04 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0051](adr/0051-pin-the-benchmark-window-and-flag-unofficial-runs.md) | Pin the benchmark window and flag runs that are not official | 2026-12-04 (first written down) | Working choice, not confirmed | Performance |
| [ADR-0052](adr/0052-require-macos-27.md) | Require macOS 27.0 | 2026-12-05 | Accepted | Technology |
| [ADR-0053](adr/0053-use-gix-imara-diff.md) | Use `gix-imara-diff` 0.3.4 for the line diff | 2026-12-05 (first written down) | Working choice, not confirmed | Technology |
| [ADR-0054](adr/0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md) | Hold back diffs over 20,000 lines or 5 MiB, and refuse "Load anyway" above a ceiling | 2026-12-05 (first written down) | Working choice, not confirmed | Performance |
| [ADR-0055](adr/0055-use-myers-above-100000-lines.md) | Use Myers instead of histogram above 100,000 lines | 2026-12-05 (first written down) | Working choice, not confirmed | Performance |
| [ADR-0056](adr/0056-run-each-diff-on-its-own-thread.md) | Run each diff on its own thread and drop stale results | 2026-12-05 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0057](adr/0057-list-changed-files-with-two-diff-tree-runs.md) | List a commit's changed files with two concurrent `git diff-tree` runs | 2026-12-05 (first written down) | Working choice, not confirmed | Performance |
| [ADR-0058](adr/0058-open-two-more-readers-while-a-diff-is-open.md) | Open two more `git cat-file` processes while a diff is open | 2026-12-05 (first written down) | Working choice, not confirmed | Performance |
| [ADR-0059](adr/0059-cancel-a-git-read-only-after-it-stalls.md) | Cancel a `git` read for a newer request only after it has stalled for 100 ms | 2026-12-05 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0060](adr/0060-diff-view-behaviour-of-iteration-2.md) | Set the diff view's whitespace, closing and word-mark rules of iteration 2 | 2026-12-05 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0061](adr/0061-parse-commit-objects-in-the-details-worker.md) | Lay out commit details in three parts and parse commit objects in the details worker | 2026-12-05 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0062](adr/0062-use-the-native-menu-bar-on-macos-only.md) | Use the native menu bar on macOS and keyboard shortcuts on Windows | 2026-12-05 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0063](adr/0063-watch-the-git-folder-and-the-working-files.md) | Watch both the `.git` folder and the working files, one refresh per burst | 2026-12-06 | Accepted | Architecture |
| [ADR-0064](adr/0064-refresh-automatically-only-while-the-window-can-be-seen.md) | Refresh automatically only while the window can be seen | 2026-12-06 | Accepted | Performance |
| [ADR-0065](adr/0065-keep-the-users-place-across-a-refresh.md) | Keep the user's place across a refresh | 2026-12-06 | Accepted | Architecture |
| [ADR-0066](adr/0066-fall-back-when-a-folder-cannot-be-watched.md) | Fall back to manual and on-activation refresh when a folder cannot be watched | 2026-12-06 | Amended | Architecture |
| [ADR-0067](adr/0067-pick-the-watcher-by-measurement.md) | Pick the file watcher by measurement: lower idle memory wins, within 1 MB fewer dependencies | 2026-12-06 | Accepted | Technology |
| [ADR-0068](adr/0068-ask-the-user-after-30-seconds-of-git-silence.md) | Ask the user after 30 seconds of Git silence; stop nothing the user started without a click | 2026-12-06 | Accepted | Architecture |
| [ADR-0069](adr/0069-stop-a-silent-refresh-after-45-seconds.md) | Stop a silent automatic-refresh run after 45 seconds and retry once after 3 minutes | 2026-12-06 | Accepted | Architecture |
| [ADR-0070](adr/0070-never-run-programs-a-repository-names.md) | Never run programs that a repository's configuration names | 2026-12-06 | Accepted | Security |
| [ADR-0071](adr/0071-benchmark-iteration-3-with-the-watcher-on.md) | Add a refs data set and record refresh figures beside the three gates | 2026-12-06 | Accepted | Performance |
| [ADR-0072](adr/0072-test-the-watcher-with-injected-events.md) | Test the watcher's logic with injected events, plus a few real-file tests | 2026-12-06 | Accepted | Testing |
| [ADR-0073](adr/0073-use-our-own-calls-to-the-os-for-file-watching.md) | Use our own thin calls to the operating system for file watching, not `notify` | 2026-12-06 | Accepted | Technology |
| [ADR-0074](adr/0074-interview-through-the-question-dialog.md) | Interview through the question dialog; only the maintainer answers | 2026-12-06 | Accepted | Process |
| [ADR-0075](adr/0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md) | Add code review and documentation iterations, with a security pass, before milestone 1 is complete | 2026-12-06 | Accepted | Process |
| [ADR-0076](adr/0076-switch-off-every-filter-driver-for-working-file-reads.md) | Switch off every filter driver when Git reads working files | 2026-12-07 | Working choice, not confirmed | Security |
| [ADR-0077](adr/0077-read-stashes-with-a-typed-log-run.md) | Read stashes with a typed `git log -g` run; never run `stash` or `reflog` | 2026-12-07 | Working choice, not confirmed | Security |
| [ADR-0078](adr/0078-read-only-a-work-tree-that-belongs-to-the-repository.md) | Read only a work tree whose `.git` is this repository's | 2026-12-07 | Working choice, not confirmed | Security |
| [ADR-0079](adr/0079-allow-only-typed-git-runs.md) | Allow only typed Git runs built from fixed templates | 2026-12-07 | Working choice, not confirmed | Security |
| [ADR-0080](adr/0080-threat-model-for-reading-a-repository.md) | Defend the user against a repository someone else made (threat model) | 2026-12-07 | Working choice, not confirmed | Security |
| [ADR-0081](adr/0081-investigate-memory-kept-by-refresh-and-large-diffs.md) | Investigate the memory kept after a refresh and a large diff, and try a separate memory zone | 2026-12-08 | Superseded | Performance |
| [ADR-0082](adr/0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md) | Keep how a refresh treats a hidden window, a rebuild and a failure; fix two details | 2026-12-08 | Accepted | Architecture |
| [ADR-0083](adr/0083-accept-iteration-3s-stash-behaviour.md) | Accept the 250 ms stash wait and the known issues of reading and drawing stashes | 2026-12-08 | Amended | Architecture |
| [ADR-0084](adr/0084-read-the-ignored-folder-list-when-ignore-rules-change.md) | Read the ignored-folder list again when ignore rules change | 2026-12-08 | Accepted | Performance |
| [ADR-0085](adr/0085-accept-the-watchers-known-limits.md) | Accept five known limits of the file watcher and fix two | 2026-12-08 | Accepted | Architecture |
| [ADR-0086](adr/0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md) | Accept the Git time-out texts and offer the rows loaded after a failure | 2026-12-08 | Accepted | Architecture |
| [ADR-0087](adr/0087-count-ahead-and-behind-for-all-branches-with-a-fallback.md) | Count ahead and behind for all branches, falling back after 500 ms | 2026-12-08 | Superseded | Performance |
| [ADR-0088](adr/0088-strip-git-variables-from-gits-environment.md) | Remove every `GIT_*`, pager and editor variable from Git's environment | 2026-12-08 | Accepted | Security |
| [ADR-0089](adr/0089-require-git-2-31-0.md) | Require Git 2.31.0 or newer | 2026-12-08 | Accepted | Technology |
| [ADR-0090](adr/0090-accept-the-filtered-file-count-and-interface-deviations.md) | Accept the count of filtered files that cannot be judged, and three interface details of iteration 3 | 2026-12-08 | Accepted | Architecture |
| [ADR-0091](adr/0091-reduce-refresh-memory-at-the-source.md) | Reduce the memory a refresh keeps at the source, with no separate zone | 2026-12-09 | Accepted | Performance |
| [ADR-0092](adr/0092-find-stashes-in-reftable-repositories.md) | Find stashes in reftable repositories with one listing after the history starts | 2026-12-09 | Accepted | Architecture |
| [ADR-0093](adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md) | Leave the memory kept after a large diff as a known issue on macOS | 2026-12-09 | Accepted | Performance |
| [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md) | Close iteration 3: run the benchmark that night, accept the idle-memory risk, add a fix round | 2026-12-09 | Accepted | Process |
| [ADR-0095](adr/0095-run-the-macos-ci-locally.md) | Run the macOS CI locally with a script in the repository | 2026-12-09 | Accepted | Testing |
| [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md) | Confirm or change twenty open choices of iteration 3: watcher, GPUI pin, ignored folders, stashes, notes | 2026-12-09 | Amended | Process |
| [ADR-0097](adr/0097-count-ahead-and-behind-in-batches.md) | Count ahead and behind in batches, with a 3-second safety net and a cache | 2026-12-10 | Accepted | Performance |
| [ADR-0098](adr/0098-move-the-gpui-pin-past-the-display-sleep-fix.md) | Move the GPUI pin past the display-sleep fix | 2026-12-10 | Amended | Technology |
| [ADR-0099](adr/0099-postpone-the-third-window-drawable.md) | Measure the third window drawable later, and ask upstream first | 2026-12-10 | Open | Performance |
| [ADR-0100](adr/0100-lift-the-gates-to-350-ms-and-120-mb.md) | Lift the first-rows gate to 350 ms and the idle memory gate to 120 MB | 2026-12-10 | Accepted | Performance |
| [ADR-0101](adr/0101-keep-background-tabs-loaded.md) | Keep background tabs loaded, and open one tab per repository | 2026-12-10 | Accepted | Architecture |
| [ADR-0102](adr/0102-save-the-session-in-one-small-text-file.md) | Save the session in one small line-based file in the per-user folder | 2026-12-10 | Accepted | Architecture |
| [ADR-0103](adr/0103-use-nucleo-matcher-without-rayon.md) | Use `nucleo-matcher` alone, without rayon, for the finder | 2026-12-10 | Accepted | Technology |
| [ADR-0104](adr/0104-search-the-subject-the-author-and-the-hash.md) | Search the first message line, the author and the hash | 2026-12-10 | Accepted | Architecture |
| [ADR-0105](adr/0105-redact-the-start-of-the-path-in-published-screenshots.md) | Redact the start of the path in published screenshots | 2026-12-10 | Accepted | Documentation |
| [ADR-0106](adr/0106-version-the-product-from-0-4-0.md) | Version the product: `0.<iteration>.0`, one source in `Cargo.toml` | 2026-12-11 | Accepted | Release |
| [ADR-0107](adr/0107-release-by-pushing-a-version-tag.md) | Release by pushing a version tag; a workflow publishes a pre-release | 2026-12-11 | Accepted | Release |
| [ADR-0108](adr/0108-read-a-files-history-with-git-log-follow.md) | Read a file's history with a streamed `git log --follow`, plus a run for later commits | 2026-12-11 | Accepted | Architecture |
| [ADR-0109](adr/0109-stream-blame-with-git-blame-incremental.md) | Stream blame with `git blame --incremental`, moved and copied lines off | 2026-12-11 | Accepted | Architecture |
| [ADR-0110](adr/0110-keep-an-unreadable-settings-file-as-a-backup.md) | Keep an unreadable settings file aside as a backup | 2026-12-11 | Accepted | Architecture |
| [ADR-0111](adr/0111-force-the-native-windows-title-bar-dark.md) | Force the native Windows title bar dark and colour it to match | 2026-12-11 | Accepted | Architecture |
| [ADR-0112](adr/0112-record-file-history-and-blame-figures-without-gating.md) | Record file history and blame figures without gating them | 2026-12-11 | Accepted | Performance |
| [ADR-0113](adr/0113-give-each-saved-size-exactly-one-settings-key.md) | Give each saved size exactly one settings key | 2026-12-13 (first written down) | Working choice, not confirmed | Architecture |
| [ADR-0114](adr/0114-rewrite-the-readme-for-a-newcomer.md) | Rewrite the README for a developer who has never heard of the tool | 2026-12-13 | Accepted | Documentation |
| [ADR-0115](adr/0115-write-in-a-confident-plain-voice.md) | Write in a confident, plain voice | 2026-12-13 | Accepted | Documentation |
| [ADR-0116](adr/0116-link-technical-detail-from-the-readme.md) | Link technical detail from the README instead of showing it | 2026-12-13 | Accepted | Documentation |
| [ADR-0117](adr/0117-show-more-pictures-of-the-application.md) | Show more pictures: stills and short animations on a demo repository | 2026-12-13 | Accepted | Documentation |
| [ADR-0118](adr/0118-publish-a-documentation-site-with-mkdocs.md) | Publish a documentation site with MkDocs and Material on GitHub Pages | 2026-12-13 | Accepted | Documentation |
| [ADR-0119](adr/0119-record-one-numbered-record-per-decision.md) | Record one numbered record per decision | 2026-12-13 | Accepted | Documentation |
| [ADR-0120](adr/0120-draw-diagrams-in-mermaid-with-a-few-svg-pictures.md) | Draw diagrams in Mermaid, with a few hand-drawn SVG pictures | 2026-12-13 | Accepted | Documentation |
| [ADR-0121](adr/0121-move-documents-freely-and-lose-nothing.md) | Move documents freely, lose nothing, and prove no link breaks | 2026-12-13 | Accepted | Documentation |
| [ADR-0122](adr/0122-give-the-technical-pages-a-high-level-of-detail.md) | Give the site's technical parts a high level of detail | 2026-12-13 | Accepted | Documentation |
| [ADR-0123](adr/0123-keep-or-free-the-icon-cache.md) | Open question: keep the icon cache at 256 shapes, free it after idle, or raise the bound | 2026-12-13 | Open | Performance |
| [ADR-0124](adr/0124-stacked-letters-of-the-collapsed-strips.md) | Open question: draw the collapsed strips' letters with fewer elements | 2026-12-13 | Open | Performance |
| [ADR-0125](adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md) | Add further feature iterations to milestone 1 before its code review and documentation iterations | 2026-12-13 | Accepted | Process |
| [ADR-0126](adr/0126-number-the-first-further-feature-iteration-0-6-0.md) | The first further feature iteration of milestone 1 is version 0.6.0; 1.0.0 comes after the reviews | 2026-12-13 | Accepted | Release |
| [ADR-0127](adr/0127-number-the-second-further-feature-iteration-0-7-0.md) | The second further feature iteration of milestone 1 is version 0.7.0 | 2026-12-15 | Accepted | Release |
| [ADR-0128](adr/0128-hide-and-solo-with-an-index-of-visible-rows.md) | Hide and solo with an index of visible rows over the one table | 2026-12-15 | Accepted | Architecture |
| [ADR-0129](adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md) | One tracked tooltip drawn by the graph, and a separate small reader for co-authors | 2026-12-15 | Accepted | Architecture |
| [ADR-0130](adr/0130-fix-round-0-6-1-and-its-scope.md) | Iteration 6's fix round is version 0.6.1, and its scope is decided | 2026-12-21 | Accepted | Release |
| [ADR-0131](adr/0131-benchmark-with-several-scroll-launches-and-the-median.md) | A benchmark run makes several scroll launches and reports the median | 2026-12-21 | Accepted | Performance |
| [ADR-0132](adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md) | Round 0.6.2 moves GPUI to its new repository and upgrades the dependencies | 2026-12-29 | Accepted | Release |
| [ADR-0133](adr/0133-rust-edition-2024-first-package-of-0-7-0.md) | Move to Rust edition 2024 and its formatting as the first code package of 0.7.0 | 2027-01-01 | Accepted | Technology |
| [ADR-0134](adr/0134-third-party-notices-file.md) | Ship a third-party notices file beside the program, for the shipped crates | 2027-01-01 | Accepted | Release |
| [ADR-0135](adr/0135-check-licences-and-advisories-with-cargo-deny.md) | Check licences and advisories with `cargo deny` in CI | 2027-01-01 | Accepted | Security |
| [ADR-0136](adr/0136-record-the-0-7-0-figures-without-a-new-gate.md) | Record the figures of the 0.7.0 features without a new gate | 2027-01-01 | Accepted | Performance |
| [ADR-0137](adr/0137-zoom-scales-the-panels-not-the-window.md) | Zoom scales the panels, not the window | 2027-01-01 | Accepted | Architecture |

## Records that do not hold as decided

Open questions, working choices the maintainer has not confirmed, and decisions that were replaced.

- [ADR-0035](adr/0035-split-the-code-into-a-core-and-an-application-crate.md): Split the code into a core crate and an application crate. Working choice, not confirmed (a proposal in use).
- [ADR-0036](adr/0036-use-the-bundle-identifier-io-github-davidbejar-gitmedussa.md): Use the macOS bundle identifier `io.github.davidbejar.gitmedussa`. Working choice, not confirmed (a proposal in use).
- [ADR-0037](adr/0037-build-windows-installers-with-inno-setup.md): Build the Windows installers with Inno Setup 6. Working choice, not confirmed (a proposal in use).
- [ADR-0038](adr/0038-abort-on-panic-in-release-builds.md): Abort on panic in release builds. Working choice, not confirmed (in use).
- [ADR-0050](adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md): Switch the graph to a compact layout below 734 px. Working choice, not confirmed (a proposal in use).
- [ADR-0051](adr/0051-pin-the-benchmark-window-and-flag-unofficial-runs.md): Pin the benchmark window and flag runs that are not official. Working choice, not confirmed (a proposal in use).
- [ADR-0053](adr/0053-use-gix-imara-diff.md): Use `gix-imara-diff` 0.3.4 for the line diff. Working choice, not confirmed (a proposal in use).
- [ADR-0054](adr/0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md): Hold back diffs over 20,000 lines or 5 MiB, and refuse "Load anyway" above a ceiling. Working choice, not confirmed (a proposal in use).
- [ADR-0055](adr/0055-use-myers-above-100000-lines.md): Use Myers instead of histogram above 100,000 lines. Working choice, not confirmed (a proposal in use).
- [ADR-0056](adr/0056-run-each-diff-on-its-own-thread.md): Run each diff on its own thread and drop stale results. Working choice, not confirmed (a proposal in use).
- [ADR-0057](adr/0057-list-changed-files-with-two-diff-tree-runs.md): List a commit's changed files with two concurrent `git diff-tree` runs. Working choice, not confirmed (a proposal in use).
- [ADR-0058](adr/0058-open-two-more-readers-while-a-diff-is-open.md): Open two more `git cat-file` processes while a diff is open. Working choice, not confirmed (a proposal in use).
- [ADR-0059](adr/0059-cancel-a-git-read-only-after-it-stalls.md): Cancel a `git` read for a newer request only after it has stalled for 100 ms. Working choice, not confirmed (a proposal in use).
- [ADR-0060](adr/0060-diff-view-behaviour-of-iteration-2.md): Set the diff view's whitespace, closing and word-mark rules of iteration 2. Working choice, not confirmed (a proposal in use).
- [ADR-0061](adr/0061-parse-commit-objects-in-the-details-worker.md): Lay out commit details in three parts and parse commit objects in the details worker. Working choice, not confirmed (a proposal in use).
- [ADR-0062](adr/0062-use-the-native-menu-bar-on-macos-only.md): Use the native menu bar on macOS and keyboard shortcuts on Windows. Working choice, not confirmed (a proposal in use).
- [ADR-0076](adr/0076-switch-off-every-filter-driver-for-working-file-reads.md): Switch off every filter driver when Git reads working files. Working choice, not confirmed (a proposal in use).
- [ADR-0077](adr/0077-read-stashes-with-a-typed-log-run.md): Read stashes with a typed `git log -g` run; never run `stash` or `reflog`. Working choice, not confirmed (a proposal in use).
- [ADR-0078](adr/0078-read-only-a-work-tree-that-belongs-to-the-repository.md): Read only a work tree whose `.git` is this repository's. Working choice, not confirmed (a proposal in use).
- [ADR-0079](adr/0079-allow-only-typed-git-runs.md): Allow only typed Git runs built from fixed templates. Working choice, not confirmed (a proposal in use, part of the threat model, ADR-0080).
- [ADR-0080](adr/0080-threat-model-for-reading-a-repository.md): Defend the user against a repository someone else made (threat model). Working choice, not confirmed (a proposal until the security pass, ADR-0075).
- [ADR-0081](adr/0081-investigate-memory-kept-by-refresh-and-large-diffs.md): Investigate the memory kept after a refresh and a large diff, and try a separate memory zone. Superseded by ADR-0091 and ADR-0093.
- [ADR-0087](adr/0087-count-ahead-and-behind-for-all-branches-with-a-fallback.md): Count ahead and behind for all branches, falling back after 500 ms. Superseded by ADR-0097.
- [ADR-0099](adr/0099-postpone-the-third-window-drawable.md): Measure the third window drawable later, and ask upstream first. Open (measure only in round 0.6.2).
- [ADR-0113](adr/0113-give-each-saved-size-exactly-one-settings-key.md): Give each saved size exactly one settings key. Working choice, not confirmed (in use).
- [ADR-0123](adr/0123-keep-or-free-the-icon-cache.md): Open question: keep the icon cache at 256 shapes, free it after idle, or raise the bound. Open.
- [ADR-0124](adr/0124-stacked-letters-of-the-collapsed-strips.md): Open question: draw the collapsed strips' letters with fewer elements. Open.

## Records by area

### Architecture

- [ADR-0001](adr/0001-put-speed-first-then-the-interface-then-one-codebase.md): Put speed and low memory first, the interface second, one codebase third (Accepted)
- [ADR-0018](adr/0018-screen-reader-support-is-not-a-goal.md): Screen-reader support is not a goal (Accepted)
- [ADR-0023](adr/0023-read-through-long-lived-git-processes.md): Read through long-lived `git` processes; start `git` for each write (Amended)
- [ADR-0035](adr/0035-split-the-code-into-a-core-and-an-application-crate.md): Split the code into a core crate and an application crate (Working choice, not confirmed)
- [ADR-0038](adr/0038-abort-on-panic-in-release-builds.md): Abort on panic in release builds (Working choice, not confirmed)
- [ADR-0041](adr/0041-never-write-into-a-repository-in-milestone-1.md): Never write into a repository in milestone 1 (Accepted)
- [ADR-0042](adr/0042-build-the-long-lived-git-process-in-iteration-2.md): Build the long-lived `git` process in iteration 2, with its first user (Accepted)
- [ADR-0044](adr/0044-compute-line-diffs-in-rust.md): Compute line diffs in Rust; Git only lists files and hands over contents (Accepted)
- [ADR-0046](adr/0046-serve-file-contents-through-one-cat-file-per-repository.md): Serve file contents through one `git cat-file --batch` per open repository (Accepted)
- [ADR-0047](adr/0047-compare-a-merge-commit-with-its-first-parent.md): Compare a merge commit with its first parent (Accepted)
- [ADR-0050](adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md): Switch the graph to a compact layout below 734 px (Working choice, not confirmed)
- [ADR-0056](adr/0056-run-each-diff-on-its-own-thread.md): Run each diff on its own thread and drop stale results (Working choice, not confirmed)
- [ADR-0059](adr/0059-cancel-a-git-read-only-after-it-stalls.md): Cancel a `git` read for a newer request only after it has stalled for 100 ms (Working choice, not confirmed)
- [ADR-0060](adr/0060-diff-view-behaviour-of-iteration-2.md): Set the diff view's whitespace, closing and word-mark rules of iteration 2 (Working choice, not confirmed)
- [ADR-0061](adr/0061-parse-commit-objects-in-the-details-worker.md): Lay out commit details in three parts and parse commit objects in the details worker (Working choice, not confirmed)
- [ADR-0062](adr/0062-use-the-native-menu-bar-on-macos-only.md): Use the native menu bar on macOS and keyboard shortcuts on Windows (Working choice, not confirmed)
- [ADR-0063](adr/0063-watch-the-git-folder-and-the-working-files.md): Watch both the `.git` folder and the working files, one refresh per burst (Accepted)
- [ADR-0065](adr/0065-keep-the-users-place-across-a-refresh.md): Keep the user's place across a refresh (Accepted)
- [ADR-0066](adr/0066-fall-back-when-a-folder-cannot-be-watched.md): Fall back to manual and on-activation refresh when a folder cannot be watched (Amended)
- [ADR-0068](adr/0068-ask-the-user-after-30-seconds-of-git-silence.md): Ask the user after 30 seconds of Git silence; stop nothing the user started without a click (Accepted)
- [ADR-0069](adr/0069-stop-a-silent-refresh-after-45-seconds.md): Stop a silent automatic-refresh run after 45 seconds and retry once after 3 minutes (Accepted)
- [ADR-0082](adr/0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md): Keep how a refresh treats a hidden window, a rebuild and a failure; fix two details (Accepted)
- [ADR-0083](adr/0083-accept-iteration-3s-stash-behaviour.md): Accept the 250 ms stash wait and the known issues of reading and drawing stashes (Amended)
- [ADR-0085](adr/0085-accept-the-watchers-known-limits.md): Accept five known limits of the file watcher and fix two (Accepted)
- [ADR-0086](adr/0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md): Accept the Git time-out texts and offer the rows loaded after a failure (Accepted)
- [ADR-0090](adr/0090-accept-the-filtered-file-count-and-interface-deviations.md): Accept the count of filtered files that cannot be judged, and three interface details of iteration 3 (Accepted)
- [ADR-0092](adr/0092-find-stashes-in-reftable-repositories.md): Find stashes in reftable repositories with one listing after the history starts (Accepted)
- [ADR-0101](adr/0101-keep-background-tabs-loaded.md): Keep background tabs loaded, and open one tab per repository (Accepted)
- [ADR-0102](adr/0102-save-the-session-in-one-small-text-file.md): Save the session in one small line-based file in the per-user folder (Accepted)
- [ADR-0104](adr/0104-search-the-subject-the-author-and-the-hash.md): Search the first message line, the author and the hash (Accepted)
- [ADR-0108](adr/0108-read-a-files-history-with-git-log-follow.md): Read a file's history with a streamed `git log --follow`, plus a run for later commits (Accepted)
- [ADR-0109](adr/0109-stream-blame-with-git-blame-incremental.md): Stream blame with `git blame --incremental`, moved and copied lines off (Accepted)
- [ADR-0110](adr/0110-keep-an-unreadable-settings-file-as-a-backup.md): Keep an unreadable settings file aside as a backup (Accepted)
- [ADR-0111](adr/0111-force-the-native-windows-title-bar-dark.md): Force the native Windows title bar dark and colour it to match (Accepted)
- [ADR-0113](adr/0113-give-each-saved-size-exactly-one-settings-key.md): Give each saved size exactly one settings key (Working choice, not confirmed)
- [ADR-0128](adr/0128-hide-and-solo-with-an-index-of-visible-rows.md): Hide and solo with an index of visible rows over the one table (Accepted)
- [ADR-0129](adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md): One tracked tooltip drawn by the graph, and a separate small reader for co-authors (Accepted)
- [ADR-0137](adr/0137-zoom-scales-the-panels-not-the-window.md): Zoom scales the panels, not the window (Accepted)

### Technology

- [ADR-0013](adr/0013-write-the-core-in-rust.md): Write the core in Rust (Accepted)
- [ADR-0014](adr/0014-let-the-git-program-do-the-git-work.md): Let the `git` program do the Git work (Amended)
- [ADR-0015](adr/0015-use-the-git-installed-on-the-machine.md): Use the Git installed on the machine and bundle none (Accepted)
- [ADR-0016](adr/0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md): Support Apple Silicon Macs and Windows on x64 and ARM64 (Accepted)
- [ADR-0019](adr/0019-choose-the-ui-toolkit-by-measured-probes.md): Choose the UI toolkit by measuring GPUI and Slint probes against fixed pass marks (Accepted)
- [ADR-0022](adr/0022-use-gpui-for-the-interface.md): Use GPUI for the interface (Accepted)
- [ADR-0030](adr/0030-trial-gpui-component-before-adopting-it.md): Trial `gpui-component` before adopting it (Accepted)
- [ADR-0039](adr/0039-build-the-ui-parts-ourselves-on-gpui.md): Build the UI parts ourselves on GPUI; do not adopt `gpui-component` (Accepted)
- [ADR-0040](adr/0040-pin-gpui-to-one-zed-commit.md): Pin GPUI to one Zed commit (Amended)
- [ADR-0052](adr/0052-require-macos-27.md): Require macOS 27.0 (Accepted)
- [ADR-0053](adr/0053-use-gix-imara-diff.md): Use `gix-imara-diff` 0.3.4 for the line diff (Working choice, not confirmed)
- [ADR-0067](adr/0067-pick-the-watcher-by-measurement.md): Pick the file watcher by measurement: lower idle memory wins, within 1 MB fewer dependencies (Accepted)
- [ADR-0073](adr/0073-use-our-own-calls-to-the-os-for-file-watching.md): Use our own thin calls to the operating system for file watching, not `notify` (Accepted)
- [ADR-0089](adr/0089-require-git-2-31-0.md): Require Git 2.31.0 or newer (Accepted)
- [ADR-0098](adr/0098-move-the-gpui-pin-past-the-display-sleep-fix.md): Move the GPUI pin past the display-sleep fix (Amended)
- [ADR-0103](adr/0103-use-nucleo-matcher-without-rayon.md): Use `nucleo-matcher` alone, without rayon, for the finder (Accepted)
- [ADR-0133](adr/0133-rust-edition-2024-first-package-of-0-7-0.md): Move to Rust edition 2024 and its formatting as the first code package of 0.7.0 (Accepted)

### Performance

- [ADR-0002](adr/0002-design-for-100000-commits-and-hundreds-of-branches.md): Design and test for 100,000 commits and hundreds of branches (Amended)
- [ADR-0029](adr/0029-gate-each-iteration-on-three-speed-figures.md): Gate each iteration on three speed figures, measured on the maintainer's Mac (Amended)
- [ADR-0031](adr/0031-leave-syntax-colouring-out-of-milestone-1.md): Leave syntax colouring in diffs out of milestone 1 (Accepted)
- [ADR-0033](adr/0033-record-benchmark-results-in-the-repository.md): Record benchmark results in the repository (Accepted)
- [ADR-0048](adr/0048-do-not-load-very-large-diffs-until-asked.md): Do not load very large diffs until the user asks (Accepted)
- [ADR-0049](adr/0049-compute-a-binary-files-md5-only-on-request.md): Compute a binary file's MD5 only on request (Accepted)
- [ADR-0051](adr/0051-pin-the-benchmark-window-and-flag-unofficial-runs.md): Pin the benchmark window and flag runs that are not official (Working choice, not confirmed)
- [ADR-0054](adr/0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md): Hold back diffs over 20,000 lines or 5 MiB, and refuse "Load anyway" above a ceiling (Working choice, not confirmed)
- [ADR-0055](adr/0055-use-myers-above-100000-lines.md): Use Myers instead of histogram above 100,000 lines (Working choice, not confirmed)
- [ADR-0057](adr/0057-list-changed-files-with-two-diff-tree-runs.md): List a commit's changed files with two concurrent `git diff-tree` runs (Working choice, not confirmed)
- [ADR-0058](adr/0058-open-two-more-readers-while-a-diff-is-open.md): Open two more `git cat-file` processes while a diff is open (Working choice, not confirmed)
- [ADR-0064](adr/0064-refresh-automatically-only-while-the-window-can-be-seen.md): Refresh automatically only while the window can be seen (Accepted)
- [ADR-0071](adr/0071-benchmark-iteration-3-with-the-watcher-on.md): Add a refs data set and record refresh figures beside the three gates (Accepted)
- [ADR-0081](adr/0081-investigate-memory-kept-by-refresh-and-large-diffs.md): Investigate the memory kept after a refresh and a large diff, and try a separate memory zone (Superseded)
- [ADR-0084](adr/0084-read-the-ignored-folder-list-when-ignore-rules-change.md): Read the ignored-folder list again when ignore rules change (Accepted)
- [ADR-0087](adr/0087-count-ahead-and-behind-for-all-branches-with-a-fallback.md): Count ahead and behind for all branches, falling back after 500 ms (Superseded)
- [ADR-0091](adr/0091-reduce-refresh-memory-at-the-source.md): Reduce the memory a refresh keeps at the source, with no separate zone (Accepted)
- [ADR-0093](adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md): Leave the memory kept after a large diff as a known issue on macOS (Accepted)
- [ADR-0097](adr/0097-count-ahead-and-behind-in-batches.md): Count ahead and behind in batches, with a 3-second safety net and a cache (Accepted)
- [ADR-0099](adr/0099-postpone-the-third-window-drawable.md): Measure the third window drawable later, and ask upstream first (Open)
- [ADR-0100](adr/0100-lift-the-gates-to-350-ms-and-120-mb.md): Lift the first-rows gate to 350 ms and the idle memory gate to 120 MB (Accepted)
- [ADR-0112](adr/0112-record-file-history-and-blame-figures-without-gating.md): Record file history and blame figures without gating them (Accepted)
- [ADR-0123](adr/0123-keep-or-free-the-icon-cache.md): Open question: keep the icon cache at 256 shapes, free it after idle, or raise the bound (Open)
- [ADR-0124](adr/0124-stacked-letters-of-the-collapsed-strips.md): Open question: draw the collapsed strips' letters with fewer elements (Open)
- [ADR-0131](adr/0131-benchmark-with-several-scroll-launches-and-the-median.md): A benchmark run makes several scroll launches and reports the median (Accepted)
- [ADR-0136](adr/0136-record-the-0-7-0-figures-without-a-new-gate.md): Record the figures of the 0.7.0 features without a new gate (Accepted)

### Testing

- [ADR-0009](adr/0009-develop-test-first.md): Develop test-first (Amended)
- [ADR-0021](adr/0021-allow-untested-interface-code-in-probes-only.md): Allow untested interface code in probes, and only there (Accepted)
- [ADR-0043](adr/0043-allow-untested-code-the-test-platform-cannot-observe.md): Allow untested code only where GPUI's test platform cannot observe it (Accepted)
- [ADR-0072](adr/0072-test-the-watcher-with-injected-events.md): Test the watcher's logic with injected events, plus a few real-file tests (Accepted)
- [ADR-0095](adr/0095-run-the-macos-ci-locally.md): Run the macOS CI locally with a script in the repository (Accepted)

### Release

- [ADR-0007](adr/0007-only-the-maintainer-merges-tags-and-publishes.md): Only the maintainer merges into main, tags or publishes (Amended)
- [ADR-0017](adr/0017-publish-unsigned-builds.md): Publish unsigned builds (Accepted)
- [ADR-0028](adr/0028-ship-installers-from-every-iteration.md): Ship installers for both systems from every iteration (Accepted)
- [ADR-0036](adr/0036-use-the-bundle-identifier-io-github-davidbejar-gitmedussa.md): Use the macOS bundle identifier `io.github.davidbejar.gitmedussa` (Working choice, not confirmed)
- [ADR-0037](adr/0037-build-windows-installers-with-inno-setup.md): Build the Windows installers with Inno Setup 6 (Working choice, not confirmed)
- [ADR-0106](adr/0106-version-the-product-from-0-4-0.md): Version the product: `0.<iteration>.0`, one source in `Cargo.toml` (Accepted)
- [ADR-0107](adr/0107-release-by-pushing-a-version-tag.md): Release by pushing a version tag; a workflow publishes a pre-release (Accepted)
- [ADR-0126](adr/0126-number-the-first-further-feature-iteration-0-6-0.md): The first further feature iteration of milestone 1 is version 0.6.0; 1.0.0 comes after the reviews (Accepted)
- [ADR-0127](adr/0127-number-the-second-further-feature-iteration-0-7-0.md): The second further feature iteration of milestone 1 is version 0.7.0 (Accepted)
- [ADR-0130](adr/0130-fix-round-0-6-1-and-its-scope.md): Iteration 6's fix round is version 0.6.1, and its scope is decided (Accepted)
- [ADR-0132](adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md): Round 0.6.2 moves GPUI to its new repository and upgrades the dependencies (Accepted)
- [ADR-0134](adr/0134-third-party-notices-file.md): Ship a third-party notices file beside the program, for the shipped crates (Accepted)

### Security

- [ADR-0045](adr/0045-never-run-external-diff-programs-or-textconv.md): Never run external diff programs or textconv filters (Accepted)
- [ADR-0070](adr/0070-never-run-programs-a-repository-names.md): Never run programs that a repository's configuration names (Accepted)
- [ADR-0076](adr/0076-switch-off-every-filter-driver-for-working-file-reads.md): Switch off every filter driver when Git reads working files (Working choice, not confirmed)
- [ADR-0077](adr/0077-read-stashes-with-a-typed-log-run.md): Read stashes with a typed `git log -g` run; never run `stash` or `reflog` (Working choice, not confirmed)
- [ADR-0078](adr/0078-read-only-a-work-tree-that-belongs-to-the-repository.md): Read only a work tree whose `.git` is this repository's (Working choice, not confirmed)
- [ADR-0079](adr/0079-allow-only-typed-git-runs.md): Allow only typed Git runs built from fixed templates (Working choice, not confirmed)
- [ADR-0080](adr/0080-threat-model-for-reading-a-repository.md): Defend the user against a repository someone else made (threat model) (Working choice, not confirmed)
- [ADR-0088](adr/0088-strip-git-variables-from-gits-environment.md): Remove every `GIT_*`, pager and editor variable from Git's environment (Accepted)
- [ADR-0135](adr/0135-check-licences-and-advisories-with-cargo-deny.md): Check licences and advisories with `cargo deny` in CI (Accepted)

### Process

- [ADR-0003](adr/0003-interview-the-maintainer-first.md): Interview the maintainer before planning, and ask rather than assume (Amended)
- [ADR-0004](adr/0004-explain-the-work-then-wait-for-a-go.md): Explain the work packages, then wait for an explicit go (Amended)
- [ADR-0005](adr/0005-the-main-session-orchestrates-subagents-make-changes.md): The main session orchestrates; subagents make every change (Accepted)
- [ADR-0006](adr/0006-fit-each-subagent-to-its-task.md): Fit each subagent's model and effort to its task; Opus writes sensitive code (Accepted)
- [ADR-0008](adr/0008-name-every-subagents-model-and-effort.md): Name every subagent's model and effort; Opus is the highest model (Accepted)
- [ADR-0010](adr/0010-research-design-architecture-then-roadmap.md): Research, then design, then architecture, then the roadmap (Accepted)
- [ADR-0011](adr/0011-never-commit-to-main.md): Never commit to main; every change reaches it through a pull request (Accepted)
- [ADR-0012](adr/0012-commits-name-the-model-that-made-them.md): Commits name the model that made them (Accepted)
- [ADR-0020](adr/0020-keep-probe-code-as-frozen-reference.md): Keep probe code under `spikes/` as frozen reference (Accepted)
- [ADR-0024](adr/0024-build-milestone-1-as-a-read-only-viewer.md): Build in four milestones, starting with a read-only viewer (Amended)
- [ADR-0025](adr/0025-run-each-iteration-on-its-own-branch.md): Run each iteration on its own branch, with one go and one pull request (Accepted)
- [ADR-0026](adr/0026-review-every-piece-of-work-independently.md): Review every piece of work independently before it is merged (Accepted)
- [ADR-0027](adr/0027-park-questions-and-continue.md): Park open questions and continue (Accepted)
- [ADR-0032](adr/0032-give-agents-rust-analyzer-and-gpui-skills.md): Give the agents rust-analyzer, the GPUI test skill and a project GPUI rules skill (Accepted)
- [ADR-0034](adr/0034-work-in-parallel-in-separate-worktrees.md): Work in parallel in separate worktrees, at most two builds at once (Accepted)
- [ADR-0074](adr/0074-interview-through-the-question-dialog.md): Interview through the question dialog; only the maintainer answers (Accepted)
- [ADR-0075](adr/0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md): Add code review and documentation iterations, with a security pass, before milestone 1 is complete (Accepted)
- [ADR-0094](adr/0094-close-iteration-3-and-plan-a-fix-round.md): Close iteration 3: run the benchmark that night, accept the idle-memory risk, add a fix round (Accepted)
- [ADR-0096](adr/0096-answer-iteration-3s-open-questions.md): Confirm or change twenty open choices of iteration 3: watcher, GPUI pin, ignored folders, stashes, notes (Amended)
- [ADR-0125](adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md): Add further feature iterations to milestone 1 before its code review and documentation iterations (Accepted)

### Documentation

- [ADR-0105](adr/0105-redact-the-start-of-the-path-in-published-screenshots.md): Redact the start of the path in published screenshots (Accepted)
- [ADR-0114](adr/0114-rewrite-the-readme-for-a-newcomer.md): Rewrite the README for a developer who has never heard of the tool (Accepted)
- [ADR-0115](adr/0115-write-in-a-confident-plain-voice.md): Write in a confident, plain voice (Accepted)
- [ADR-0116](adr/0116-link-technical-detail-from-the-readme.md): Link technical detail from the README instead of showing it (Accepted)
- [ADR-0117](adr/0117-show-more-pictures-of-the-application.md): Show more pictures: stills and short animations on a demo repository (Accepted)
- [ADR-0118](adr/0118-publish-a-documentation-site-with-mkdocs.md): Publish a documentation site with MkDocs and Material on GitHub Pages (Accepted)
- [ADR-0119](adr/0119-record-one-numbered-record-per-decision.md): Record one numbered record per decision (Accepted)
- [ADR-0120](adr/0120-draw-diagrams-in-mermaid-with-a-few-svg-pictures.md): Draw diagrams in Mermaid, with a few hand-drawn SVG pictures (Accepted)
- [ADR-0121](adr/0121-move-documents-freely-and-lose-nothing.md): Move documents freely, lose nothing, and prove no link breaks (Accepted)
- [ADR-0122](adr/0122-give-the-technical-pages-a-high-level-of-detail.md): Give the site's technical parts a high level of detail (Accepted)
