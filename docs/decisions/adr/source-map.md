# Source map of the old decisions file

Where every heading, table row and dated entry of the old `docs/architecture/decisions.md` went. For anyone following an old reference or checking that nothing was lost.

Line numbers refer to the file as it was before the move (the parent of the commit that split it). Blank lines and table headers are not listed. Where a part went to two places, the first holds it in full and the others quote it or link to it.

## Architecture and technology decisions

| Lines | Entry | Now in |
|---|---|---|
| 1 to 5 | Title and introduction | [decision records index](../index.md) |

## Decided

| Lines | Entry | Now in |
|---|---|---|
| 11 | Core language (2026-11-30) | [ADR-0013](0013-write-the-core-in-rust.md) |
| 12 | Git engine (2026-11-30) | [ADR-0014](0014-let-the-git-program-do-the-git-work.md) |
| 13 | Which Git (2026-11-30) | [ADR-0015](0015-use-the-git-installed-on-the-machine.md) |
| 14 | Platforms (2026-11-30) | [ADR-0016](0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md) |
| 15 | Releases (2026-11-30) | [ADR-0017](0017-publish-unsigned-builds.md) |
| 16 | Accessibility (2026-11-30) | [ADR-0018](0018-screen-reader-support-is-not-a-goal.md) |
| 17 to 19 | How the UI toolkit is chosen; Probe pass marks; Probe decision rule (2026-11-30) | [ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md) |
| 20 | Probe code (2026-11-30, kept as reference 2026-12-03) | [ADR-0020](0020-keep-probe-code-as-frozen-reference.md) |
| 21 | Testing in probes (2026-11-30) | [ADR-0021](0021-allow-untested-interface-code-in-probes-only.md) |
| 22 | UI toolkit (2026-12-02) | [ADR-0022](0022-use-gpui-for-the-interface.md) |
| 23 | Git read path (2026-12-03) | [ADR-0023](0023-read-through-long-lived-git-processes.md) |
| 24 | Milestones and milestone 1 scope (2026-12-03) | [ADR-0024](0024-build-milestone-1-as-a-read-only-viewer.md) |
| 25 | Iteration branch flow (2026-12-03) | [ADR-0025](0025-run-each-iteration-on-its-own-branch.md) |
| 26 | Independent review (2026-12-03) | [ADR-0026](0026-review-every-piece-of-work-independently.md) |
| 27 | Park and continue (2026-12-03) | [ADR-0027](0027-park-questions-and-continue.md) |
| 28 | Installers from the start (2026-12-03) | [ADR-0028](0028-ship-installers-from-every-iteration.md) |
| 29 | Speed gates and who benchmarks (2026-12-03) | [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md) |
| 30 | Component library trial before adoption (2026-12-03) | [ADR-0030](0030-trial-gpui-component-before-adopting-it.md) |
| 31 | Syntax colouring in diffs (2026-12-03) | [ADR-0031](0031-leave-syntax-colouring-out-of-milestone-1.md) |
| 32 | Agent tooling (2026-12-03) | [ADR-0032](0032-give-agents-rust-analyzer-and-gpui-skills.md) |
| 33 | Benchmark results (2026-12-03) | [ADR-0033](0033-record-benchmark-results-in-the-repository.md) |
| 34 | Parallel work (2026-12-03) | [ADR-0034](0034-work-in-parallel-in-separate-worktrees.md) |
| 35 | UI parts (2026-12-04) | [ADR-0039](0039-build-the-ui-parts-ourselves-on-gpui.md) |
| 36 | GPUI pin (2026-12-04) | [ADR-0040](0040-pin-gpui-to-one-zed-commit.md) |
| 37 | Milestone 1 never writes into a repository (2026-12-04) | [ADR-0041](0041-never-write-into-a-repository-in-milestone-1.md) |
| 38 | When the long-lived git process is built (2026-12-04) | [ADR-0042](0042-build-the-long-lived-git-process-in-iteration-2.md) |
| 39 | Test-first exception (2026-12-04) | [ADR-0043](0043-allow-untested-code-the-test-platform-cannot-observe.md) |
| 40 | Diff engine (2026-12-04) | [ADR-0044](0044-compute-line-diffs-in-rust.md) |
| 41 | Diff safety (2026-12-04) | [ADR-0045](0045-never-run-external-diff-programs-or-textconv.md) |
| 42 | Long-lived git process (2026-12-04) | [ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md) |
| 43 | Merge commits (2026-12-04) | [ADR-0047](0047-compare-a-merge-commit-with-its-first-parent.md) |
| 44 | Large diffs (2026-12-04) | [ADR-0048](0048-do-not-load-very-large-diffs-until-asked.md) |
| 45 | Binary file hashes (2026-12-04) | [ADR-0049](0049-compute-a-binary-files-md5-only-on-request.md) |
| 46 | File watcher (2026-12-06) | [ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md) |

## Open

| Lines | Entry | Now in |
|---|---|---|
| 50 | Introduction | [decision records index](../index.md) |
| 52 to 53 | PROPOSALS of iteration 2 | [ADR-0053](0053-use-gix-imara-diff.md), [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md), [ADR-0055](0055-use-myers-above-100000-lines.md), [ADR-0056](0056-run-each-diff-on-its-own-thread.md), [ADR-0057](0057-list-changed-files-with-two-diff-tree-runs.md), [ADR-0058](0058-open-two-more-readers-while-a-diff-is-open.md), [ADR-0059](0059-cancel-a-git-read-only-after-it-stalls.md), [ADR-0060](0060-diff-view-behaviour-of-iteration-2.md), [ADR-0061](0061-parse-commit-objects-in-the-details-worker.md), [ADR-0062](0062-use-the-native-menu-bar-on-macos-only.md) |
| 54 to 56 | Large diffs not loaded above 20,000 lines or 5 MB | [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md) |
| 57 to 60 | Changed-file list | [ADR-0057](0057-list-changed-files-with-two-diff-tree-runs.md) |
| 61 | The crate layout | [ADR-0035](0035-split-the-code-into-a-core-and-an-application-crate.md) |
| 62 to 63 | The macOS bundle identifier | [ADR-0036](0036-use-the-bundle-identifier-io-github-davidbejar-gitmedussa.md) |
| 64 | Minimum macOS 27.0 (2026-12-05) | [ADR-0052](0052-require-macos-27.md) |
| 65 to 66 | Windows installer technology | [ADR-0037](0037-build-windows-installers-with-inno-setup.md) |
| 67 to 68 | panic = "abort" | [ADR-0038](0038-abort-on-panic-in-release-builds.md) |
| 69 to 70 | The minimum Git version | [ADR-0089](0089-require-git-2-31-0.md) |

## Decided: minimum Git version 2.31.0

| Lines | Entry | Now in |
|---|---|---|
| 74 to 134 | The whole section, with its evidence | [ADR-0089](0089-require-git-2-31-0.md) |

## PROPOSAL, in use: graph layout and benchmark window rules

| Lines | Entry | Now in |
|---|---|---|
| 138 to 143 | Introduction; graph layout | [ADR-0050](0050-switch-the-graph-to-a-compact-layout-below-734-px.md) |
| 144 to 150 | Benchmark window; when a run is not official | [ADR-0051](0051-pin-the-benchmark-window-and-flag-unofficial-runs.md) |

## PROPOSAL, in use: iteration 2 diff and details choices

| Lines | Entry | Now in |
|---|---|---|
| 154 to 156 | Introduction | [ADR-0053](0053-use-gix-imara-diff.md) |
| 160 | Diff library and crates | [ADR-0053](0053-use-gix-imara-diff.md) |
| 161 | Large-diff limit | [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md) |
| 162 | Ignore whitespace | [ADR-0060](0060-diff-view-behaviour-of-iteration-2.md) |
| 163 | Algorithm above 100,000 lines | [ADR-0055](0055-use-myers-above-100000-lines.md) |
| 164 | Refusing "Load anyway" | [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md) |
| 165 | Cancelling a running diff | [ADR-0056](0056-run-each-diff-on-its-own-thread.md) |
| 166 | Changed-file list | [ADR-0057](0057-list-changed-files-with-two-diff-tree-runs.md) |
| 167 | Reader processes during a diff | [ADR-0058](0058-open-two-more-readers-while-a-diff-is-open.md) |
| 168 | Cancelling a git read | [ADR-0059](0059-cancel-a-git-read-only-after-it-stalls.md) |
| 169 | Closing a diff | [ADR-0060](0060-diff-view-behaviour-of-iteration-2.md) |
| 170 | Word-level marks | [ADR-0060](0060-diff-view-behaviour-of-iteration-2.md) |
| 171 | Commit details | [ADR-0061](0061-parse-commit-objects-in-the-details-worker.md) |
| 172 | Menus and shortcuts | [ADR-0062](0062-use-the-native-menu-bar-on-macos-only.md) |
| 173 | Memory after a large diff (macOS) | [ADR-0093](0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md) |
| 175 to 186 | Not done in iteration 2; since then | [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md), [ADR-0068](0068-ask-the-user-after-30-seconds-of-git-silence.md) |

## Iteration 3: left panel, uncommitted changes, automatic refresh

| Lines | Entry | Now in |
|---|---|---|
| 190 to 192 | Introduction (interview of 2026-12-06) | [ADR-0063](0063-watch-the-git-folder-and-the-working-files.md) |
| 196 | What is watched | [ADR-0063](0063-watch-the-git-folder-and-the-working-files.md) |
| 197 to 198 | When a refresh runs on macOS; on Windows | [ADR-0064](0064-refresh-automatically-only-while-the-window-can-be-seen.md) |
| 199 | Keeping the user's place | [ADR-0065](0065-keep-the-users-place-across-a-refresh.md) |
| 200 | A folder that cannot be watched | [ADR-0066](0066-fall-back-when-a-folder-cannot-be-watched.md) |
| 201 to 202 | Watcher library comparison; Pick rule | [ADR-0067](0067-pick-the-watcher-by-measurement.md) |
| 203 | Git time-out, user's command | [ADR-0068](0068-ask-the-user-after-30-seconds-of-git-silence.md) |
| 204 | Git time-out, automatic refresh | [ADR-0069](0069-stop-a-silent-refresh-after-45-seconds.md) |
| 205 to 206 | Repository-configured programs; To verify | [ADR-0070](0070-never-run-programs-a-repository-names.md) |
| 207 | To verify, settled: filters (2026-12-07) | [ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md) |
| 208 | To verify, settled: stashes (2026-12-07) | [ADR-0077](0077-read-stashes-with-a-typed-log-run.md) |
| 209 to 211 | Speed gates; Speed, recorded and not gated; Second data set | [ADR-0071](0071-benchmark-iteration-3-with-the-watcher-on.md) |
| 212 | Watcher tests | [ADR-0072](0072-test-the-watcher-with-injected-events.md) |

## PROPOSAL, in use: iteration 3 safe reads of the work tree and the stashes

| Lines | Entry | Now in |
|---|---|---|
| 216 to 262 | Introduction, filters, how they are stopped, cost, only the runs the product needs | [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md), [ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md), [ADR-0079](0079-allow-only-typed-git-runs.md) |
| 263 to 265 | Which work tree is read | [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md), [ADR-0078](0078-read-only-a-work-tree-that-belongs-to-the-repository.md) |
| 267 to 268 | Residual gap | [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md), [ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md) |
| 270 to 282 | Stashes | [How stashes are found](../../architecture/notes/stashes.md), [ADR-0077](0077-read-stashes-with-a-typed-log-run.md) |

## PROPOSAL, for the maintainer: threat model for reading a repository

| Lines | Entry | Now in |
|---|---|---|
| 286 to 315 | Status, Defended, Not defended, Residual case | [ADR-0080](0080-threat-model-for-reading-a-repository.md) |
| 317 to 377 | Typed runs (package 2b), the guarantees, the tests | [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md), [ADR-0079](0079-allow-only-typed-git-runs.md), [ADR-0088](0088-strip-git-variables-from-gits-environment.md) |
| 379 to 390 | What the engine does not guarantee; Known gap | [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md) |

## Decisions of 2026-12-08 (iteration 3)

| Lines | Entry | Now in |
|---|---|---|
| 394 to 398 | Introduction | [ADR-0081](0081-investigate-memory-kept-by-refresh-and-large-diffs.md) |
| 400 to 409 | Memory, items 1 and 2 | [ADR-0081](0081-investigate-memory-kept-by-refresh-and-large-diffs.md) |
| 411 to 430 | Refresh behaviour, items 3 to 9 | [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md) |
| 432 to 445 | Stashes, items 10 to 15 | [ADR-0083](0083-accept-iteration-3s-stash-behaviour.md) |
| 447 to 455 | Watcher, item 16 (decision) | [ADR-0084](0084-read-the-ignored-folder-list-when-ignore-rules-change.md) |
| 457 to 496 | Item 16, as built and the two confirmed choices | [The ignored-folder list and the watcher](../../architecture/notes/ignored-folders.md) |
| 497 to 499 | Item 17 | [ADR-0084](0084-read-the-ignored-folder-list-when-ignore-rules-change.md) |
| 500 to 512 | Items 18 to 24 | [ADR-0085](0085-accept-the-watchers-known-limits.md) |
| 514 to 526 | Git time-out, items 25 to 28 | [ADR-0086](0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md) |
| 528 to 533 | Earlier packages, item 29 | [ADR-0087](0087-count-ahead-and-behind-for-all-branches-with-a-fallback.md) |
| 534 to 535 | Item 30 | [ADR-0090](0090-accept-the-filtered-file-count-and-interface-deviations.md) |
| 536 to 540 | Item 31 | [ADR-0088](0088-strip-git-variables-from-gits-environment.md) |
| 541 to 542 | Item 32 | [ADR-0089](0089-require-git-2-31-0.md) |
| 543 to 546 | Items 33 to 35 | [ADR-0090](0090-accept-the-filtered-file-count-and-interface-deviations.md) |

## Decision of 2026-12-09 (iteration 3): memory kept by a refresh

| Lines | Entry | Now in |
|---|---|---|
| 550 to 571 | The decision and how package H built it | [ADR-0091](0091-reduce-refresh-memory-at-the-source.md) |

## Decisions of 2026-12-09 (iteration 3, stash gaps)

| Lines | Entry | Now in |
|---|---|---|
| 575 to 589 | Introduction and items 1 to 4 | [ADR-0092](0092-find-stashes-in-reftable-repositories.md) |
| 591 to 620 | How the fixes package built it | [How stashes are found](../../architecture/notes/stashes.md) |

## Decisions of 2026-12-09 (iteration 3, close-out)

| Lines | Entry | Now in |
|---|---|---|
| 624 to 639 | Introduction; memory kept after a large diff is closed | [ADR-0093](0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md) |
| 641 to 651 | Other answers of the same day | [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md), [ADR-0099](0099-postpone-the-third-window-drawable.md) |
| 653 to 673 | Answers after the close-out (benchmark and follow-ups) | [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md), [ADR-0099](0099-postpone-the-third-window-drawable.md) |
| 675 to 687 | A local macOS CI (2026-12-09) | [ADR-0095](0095-run-the-macos-ci-locally.md) |
| 689 to 769 | The question rounds of the night of 2026-12-09, items 1 to 20, not asked, still open, the snake-head idea | [ADR-0096](0096-answer-iteration-3s-open-questions.md) |
| 771 to 773 | Leftover test processes | [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md) |

## Decisions of 2026-12-10 (fix round after iteration 3, ahead and behind)

| Lines | Entry | Now in |
|---|---|---|
| 777 to 817 | Items 1 to 3, working choices, known limits | [ADR-0097](0097-count-ahead-and-behind-in-batches.md) |

## Decision of 2026-12-10 (fix round after iteration 3): the GPUI pin

| Lines | Entry | Now in |
|---|---|---|
| 821 to 839 | The whole section | [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md) |

## Decisions of 2026-12-10 (fix round after iteration 3): the third window drawable

| Lines | Entry | Now in |
|---|---|---|
| 843 to 854 | The whole section | [ADR-0099](0099-postpone-the-third-window-drawable.md) |

## Decisions of 2026-12-10 (interview for iteration 4): gates, tabs, saving, matcher

| Lines | Entry | Now in |
|---|---|---|
| 858 to 879 | Introduction; Gates | [ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md), [ADR-0099](0099-postpone-the-third-window-drawable.md) |
| 881 to 886 | Tabs | [ADR-0101](0101-keep-background-tabs-loaded.md) |
| 888 to 900 | Saving between launches | [ADR-0102](0102-save-the-session-in-one-small-text-file.md) |
| 901 to 907 | An unreadable settings file (decided 2026-12-11) | [ADR-0110](0110-keep-an-unreadable-settings-file-as-a-backup.md) |
| 909 to 911 | Matcher | [ADR-0103](0103-use-nucleo-matcher-without-rayon.md) |
| 913 to 915 | Search | [ADR-0104](0104-search-the-subject-the-author-and-the-hash.md) |
| 917 to 919 | Also in iteration 4 | [ADR-0095](0095-run-the-macos-ci-locally.md) |
| 921 to 928 | Windows, tried by the maintainer on 2026-12-10 | [ADR-0016](0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md) |

## Decision of 2026-12-10 (iteration 4, package 8): the finder's matcher

| Lines | Entry | Now in |
|---|---|---|
| 932 to 946 | The decision and the findings table | [ADR-0103](0103-use-nucleo-matcher-without-rayon.md) |

## Decisions of 2026-12-11 (fix round after iteration 4): versions, tags and releases

| Lines | Entry | Now in |
|---|---|---|
| 950 to 963 | Versions | [ADR-0106](0106-version-the-product-from-0-4-0.md) |
| 965 to 979 | Tags and releases | [ADR-0107](0107-release-by-pushing-a-version-tag.md) |

## Decisions of 2026-12-11 (interview for iteration 5): file history and blame

| Lines | Entry | Now in |
|---|---|---|
| 983 to 995 | Introduction; Reading the history of a file | [ADR-0108](0108-read-a-files-history-with-git-log-follow.md) |
| 997 to 1006 | Blame | [ADR-0109](0109-stream-blame-with-git-blame-incremental.md) |
| 1008 to 1009 | Settings file | [ADR-0110](0110-keep-an-unreadable-settings-file-as-a-backup.md) |
| 1011 to 1012 | Windows title bar | [ADR-0111](0111-force-the-native-windows-title-bar-dark.md) |
| 1014 to 1017 | Benchmark | [ADR-0112](0112-record-file-history-and-blame-figures-without-gating.md) |
| 1019 to 1024 | Third window buffer | [ADR-0099](0099-postpone-the-third-window-drawable.md) |
| 1026 to 1027 | Version | [ADR-0106](0106-version-the-product-from-0-4-0.md) |

## Iteration 5: the native title bar on Windows

| Lines | Entry | Now in |
|---|---|---|
| 1031 to 1034 | The decision | [ADR-0111](0111-force-the-native-windows-title-bar-dark.md) |
| 1036 to 1075 | Mechanism, timing, colours, Windows 10, crates, tests | [The native title bar on Windows](../../architecture/notes/windows-title-bar.md) |

## Blame in the core (iteration 5, package 3)

| Lines | Entry | Now in |
|---|---|---|
| 1079 to 1191 | The whole section | [Blame in the core](../../architecture/notes/blame-core.md) |

## Iteration 5 (package 2): the file history runs

| Lines | Entry | Now in |
|---|---|---|
| 1195 to 1312 | The whole section | [The file history runs](../../architecture/notes/file-history-runs.md) |

## Iteration 5 (package 5): the file history screen

| Lines | Entry | Now in |
|---|---|---|
| 1316 to 1426 | The whole section | [The file history screen](../../architecture/notes/file-history-screen.md) |

## Iteration 5 (package 6): the File view and the blame gutter

| Lines | Entry | Now in |
|---|---|---|
| 1430 to 1532 | The whole section | [The File view and the blame gutter](../../architecture/notes/file-view-and-blame-gutter.md) |

## Iteration 5 (package 4): the "Uncommitted changes" row of the file history

| Lines | Entry | Now in |
|---|---|---|
| 1536 to 1600 | The whole section | [The "Uncommitted changes" row of the file history](../../architecture/notes/uncommitted-row.md) |

## Iteration 5 (package 8): the right-click menu on a file

| Lines | Entry | Now in |
|---|---|---|
| 1604 to 1685 | The whole section | [The right-click menu on a file](../../architecture/notes/file-context-menu.md) |

## Fix round 0.5.1 (package 3): the shared divider and the saved layout

| Lines | Entry | Now in |
|---|---|---|
| 1689 to 1759 | The whole section | [The shared divider and the saved layout](../../architecture/notes/divider-and-saved-layout.md) |
| 1725 to 1732 | The storage rule | [ADR-0113](0113-give-each-saved-size-exactly-one-settings-key.md) |

## Fix round 0.5.1 (package 4): the side panels

| Lines | Entry | Now in |
|---|---|---|
| 1763 to 1817 | The whole section | [The side panels](../../architecture/notes/side-panels.md) |

## Decisions of 2026-12-13: the documentation push

| Lines | Entry | Now in |
|---|---|---|
| 1821 to 1828 | Introduction; item 1, README | [ADR-0114](0114-rewrite-the-readme-for-a-newcomer.md) |
| 1829 to 1831 | Item 2, voice | [ADR-0115](0115-write-in-a-confident-plain-voice.md) |
| 1832 to 1833 | Item 3, technical detail linked | [ADR-0116](0116-link-technical-detail-from-the-readme.md) |
| 1834 to 1835 | Item 4, more pictures | [ADR-0117](0117-show-more-pictures-of-the-application.md) |
| 1836 to 1839 | Item 5, a documentation site | [ADR-0118](0118-publish-a-documentation-site-with-mkdocs.md) |
| 1840 to 1841 | Item 6, decision records | [ADR-0119](0119-record-one-numbered-record-per-decision.md) |
| 1842 | Item 7, diagrams | [ADR-0120](0120-draw-diagrams-in-mermaid-with-a-few-svg-pictures.md) |
| 1843 to 1845 | Item 8, moving documents | [ADR-0121](0121-move-documents-freely-and-lose-nothing.md) |
| 1846 to 1847 | Item 9, detail | [ADR-0122](0122-give-the-technical-pages-a-high-level-of-detail.md) |
| 1849 | How the site is built | [ADR-0118](0118-publish-a-documentation-site-with-mkdocs.md) |

## Records that did not come from the old file

From the standing rules of `CLAUDE.md`: [ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md), [ADR-0002](0002-design-for-100000-commits-and-hundreds-of-branches.md), [ADR-0003](0003-interview-the-maintainer-first.md), [ADR-0004](0004-explain-the-work-then-wait-for-a-go.md), [ADR-0005](0005-the-main-session-orchestrates-subagents-make-changes.md), [ADR-0006](0006-fit-each-subagent-to-its-task.md), [ADR-0007](0007-only-the-maintainer-merges-tags-and-publishes.md), [ADR-0008](0008-name-every-subagents-model-and-effort.md), [ADR-0009](0009-develop-test-first.md), [ADR-0010](0010-research-design-architecture-then-roadmap.md), [ADR-0011](0011-never-commit-to-main.md), [ADR-0012](0012-commits-name-the-model-that-made-them.md), [ADR-0074](0074-interview-through-the-question-dialog.md), [ADR-0105](0105-redact-the-start-of-the-path-in-published-screenshots.md). Their dates are the dates of the commits that first wrote each rule into `CLAUDE.md`.

From the roadmap: [ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md).
