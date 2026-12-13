# Architecture and technology decisions (moved)

The decisions that were recorded in this file are now numbered decision records, one per decision. This page keeps the old headings so that old links still land; each says where its content went.

- The [decision records](../decisions/index.md): what they are, the full list and the views by area.
- The [source map](../decisions/adr/source-map.md): every heading, row and entry of the old file and where it is now.
- The [implementation notes](notes/index.md): the long "as built" sections.

## Decided

Now in: [ADR-0013](../decisions/adr/0013-write-the-core-in-rust.md), [ADR-0014](../decisions/adr/0014-let-the-git-program-do-the-git-work.md), [ADR-0015](../decisions/adr/0015-use-the-git-installed-on-the-machine.md), [ADR-0016](../decisions/adr/0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md), [ADR-0017](../decisions/adr/0017-publish-unsigned-builds.md), [ADR-0018](../decisions/adr/0018-screen-reader-support-is-not-a-goal.md), [ADR-0019](../decisions/adr/0019-choose-the-ui-toolkit-by-measured-probes.md), [ADR-0020](../decisions/adr/0020-keep-probe-code-as-frozen-reference.md), [ADR-0021](../decisions/adr/0021-allow-untested-interface-code-in-probes-only.md), [ADR-0022](../decisions/adr/0022-use-gpui-for-the-interface.md), [ADR-0023](../decisions/adr/0023-read-through-long-lived-git-processes.md), [ADR-0024](../decisions/adr/0024-build-milestone-1-as-a-read-only-viewer.md), [ADR-0025](../decisions/adr/0025-run-each-iteration-on-its-own-branch.md), [ADR-0026](../decisions/adr/0026-review-every-piece-of-work-independently.md), [ADR-0027](../decisions/adr/0027-park-questions-and-continue.md), [ADR-0028](../decisions/adr/0028-ship-installers-from-every-iteration.md), [ADR-0029](../decisions/adr/0029-gate-each-iteration-on-three-speed-figures.md), [ADR-0030](../decisions/adr/0030-trial-gpui-component-before-adopting-it.md), [ADR-0031](../decisions/adr/0031-leave-syntax-colouring-out-of-milestone-1.md), [ADR-0032](../decisions/adr/0032-give-agents-rust-analyzer-and-gpui-skills.md), [ADR-0033](../decisions/adr/0033-record-benchmark-results-in-the-repository.md), [ADR-0034](../decisions/adr/0034-work-in-parallel-in-separate-worktrees.md), [ADR-0039](../decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md), [ADR-0040](../decisions/adr/0040-pin-gpui-to-one-zed-commit.md), [ADR-0041](../decisions/adr/0041-never-write-into-a-repository-in-milestone-1.md), [ADR-0042](../decisions/adr/0042-build-the-long-lived-git-process-in-iteration-2.md), [ADR-0043](../decisions/adr/0043-allow-untested-code-the-test-platform-cannot-observe.md), [ADR-0044](../decisions/adr/0044-compute-line-diffs-in-rust.md), [ADR-0045](../decisions/adr/0045-never-run-external-diff-programs-or-textconv.md), [ADR-0046](../decisions/adr/0046-serve-file-contents-through-one-cat-file-per-repository.md), [ADR-0047](../decisions/adr/0047-compare-a-merge-commit-with-its-first-parent.md), [ADR-0048](../decisions/adr/0048-do-not-load-very-large-diffs-until-asked.md), [ADR-0049](../decisions/adr/0049-compute-a-binary-files-md5-only-on-request.md), [ADR-0073](../decisions/adr/0073-use-our-own-calls-to-the-os-for-file-watching.md).

## Open

Now in: [decision records index](../decisions/index.md), [ADR-0035](../decisions/adr/0035-split-the-code-into-a-core-and-an-application-crate.md), [ADR-0036](../decisions/adr/0036-use-the-bundle-identifier-io-github-davidbejar-gitmedussa.md), [ADR-0037](../decisions/adr/0037-build-windows-installers-with-inno-setup.md), [ADR-0038](../decisions/adr/0038-abort-on-panic-in-release-builds.md), [ADR-0052](../decisions/adr/0052-require-macos-27.md), [ADR-0053](../decisions/adr/0053-use-gix-imara-diff.md), [ADR-0054](../decisions/adr/0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md), [ADR-0055](../decisions/adr/0055-use-myers-above-100000-lines.md), [ADR-0056](../decisions/adr/0056-run-each-diff-on-its-own-thread.md), [ADR-0057](../decisions/adr/0057-list-changed-files-with-two-diff-tree-runs.md), [ADR-0058](../decisions/adr/0058-open-two-more-readers-while-a-diff-is-open.md), [ADR-0059](../decisions/adr/0059-cancel-a-git-read-only-after-it-stalls.md), [ADR-0060](../decisions/adr/0060-diff-view-behaviour-of-iteration-2.md), [ADR-0061](../decisions/adr/0061-parse-commit-objects-in-the-details-worker.md), [ADR-0062](../decisions/adr/0062-use-the-native-menu-bar-on-macos-only.md), [ADR-0089](../decisions/adr/0089-require-git-2-31-0.md).

## Decided: minimum Git version 2.31.0

Now in: [ADR-0089](../decisions/adr/0089-require-git-2-31-0.md).

## PROPOSAL, in use: graph layout and benchmark window rules

Now in: [ADR-0050](../decisions/adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md), [ADR-0051](../decisions/adr/0051-pin-the-benchmark-window-and-flag-unofficial-runs.md).

## PROPOSAL, in use: iteration 2 diff and details choices

Now in: [ADR-0053](../decisions/adr/0053-use-gix-imara-diff.md), [ADR-0054](../decisions/adr/0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md), [ADR-0055](../decisions/adr/0055-use-myers-above-100000-lines.md), [ADR-0056](../decisions/adr/0056-run-each-diff-on-its-own-thread.md), [ADR-0057](../decisions/adr/0057-list-changed-files-with-two-diff-tree-runs.md), [ADR-0058](../decisions/adr/0058-open-two-more-readers-while-a-diff-is-open.md), [ADR-0059](../decisions/adr/0059-cancel-a-git-read-only-after-it-stalls.md), [ADR-0060](../decisions/adr/0060-diff-view-behaviour-of-iteration-2.md), [ADR-0061](../decisions/adr/0061-parse-commit-objects-in-the-details-worker.md), [ADR-0062](../decisions/adr/0062-use-the-native-menu-bar-on-macos-only.md), [ADR-0068](../decisions/adr/0068-ask-the-user-after-30-seconds-of-git-silence.md), [ADR-0093](../decisions/adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md), [The Git engine's safe reads and typed runs](notes/git-engine-safety.md).

## Iteration 3: left panel, uncommitted changes, automatic refresh

Now in: [ADR-0063](../decisions/adr/0063-watch-the-git-folder-and-the-working-files.md), [ADR-0064](../decisions/adr/0064-refresh-automatically-only-while-the-window-can-be-seen.md), [ADR-0065](../decisions/adr/0065-keep-the-users-place-across-a-refresh.md), [ADR-0066](../decisions/adr/0066-fall-back-when-a-folder-cannot-be-watched.md), [ADR-0067](../decisions/adr/0067-pick-the-watcher-by-measurement.md), [ADR-0068](../decisions/adr/0068-ask-the-user-after-30-seconds-of-git-silence.md), [ADR-0069](../decisions/adr/0069-stop-a-silent-refresh-after-45-seconds.md), [ADR-0070](../decisions/adr/0070-never-run-programs-a-repository-names.md), [ADR-0071](../decisions/adr/0071-benchmark-iteration-3-with-the-watcher-on.md), [ADR-0072](../decisions/adr/0072-test-the-watcher-with-injected-events.md), [ADR-0076](../decisions/adr/0076-switch-off-every-filter-driver-for-working-file-reads.md), [ADR-0077](../decisions/adr/0077-read-stashes-with-a-typed-log-run.md).

## PROPOSAL, in use: iteration 3 safe reads of the work tree and the stashes

Now in: [ADR-0076](../decisions/adr/0076-switch-off-every-filter-driver-for-working-file-reads.md), [ADR-0077](../decisions/adr/0077-read-stashes-with-a-typed-log-run.md), [ADR-0078](../decisions/adr/0078-read-only-a-work-tree-that-belongs-to-the-repository.md), [ADR-0079](../decisions/adr/0079-allow-only-typed-git-runs.md), [The Git engine's safe reads and typed runs](notes/git-engine-safety.md), [How stashes are found](notes/stashes.md).

## PROPOSAL, for the maintainer: threat model for reading a repository

Now in: [ADR-0079](../decisions/adr/0079-allow-only-typed-git-runs.md), [ADR-0080](../decisions/adr/0080-threat-model-for-reading-a-repository.md), [ADR-0088](../decisions/adr/0088-strip-git-variables-from-gits-environment.md), [The Git engine's safe reads and typed runs](notes/git-engine-safety.md).

## Decisions of 2026-12-08 (iteration 3)

Now in: [ADR-0081](../decisions/adr/0081-investigate-memory-kept-by-refresh-and-large-diffs.md), [ADR-0082](../decisions/adr/0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md), [ADR-0083](../decisions/adr/0083-accept-iteration-3s-stash-behaviour.md), [ADR-0084](../decisions/adr/0084-read-the-ignored-folder-list-when-ignore-rules-change.md), [ADR-0085](../decisions/adr/0085-accept-the-watchers-known-limits.md), [ADR-0086](../decisions/adr/0086-accept-the-git-time-out-texts-and-show-the-rows-loaded.md), [ADR-0087](../decisions/adr/0087-count-ahead-and-behind-for-all-branches-with-a-fallback.md), [ADR-0088](../decisions/adr/0088-strip-git-variables-from-gits-environment.md), [ADR-0089](../decisions/adr/0089-require-git-2-31-0.md), [ADR-0090](../decisions/adr/0090-accept-the-filtered-file-count-and-interface-deviations.md), [The ignored-folder list and the watcher](notes/ignored-folders.md).

## Decision of 2026-12-09 (iteration 3): memory kept by a refresh

Now in: [ADR-0091](../decisions/adr/0091-reduce-refresh-memory-at-the-source.md).

## Decisions of 2026-12-09 (iteration 3, stash gaps)

Now in: [ADR-0092](../decisions/adr/0092-find-stashes-in-reftable-repositories.md), [How stashes are found](notes/stashes.md).

## Decisions of 2026-12-09 (iteration 3, close-out)

Now in: [ADR-0093](../decisions/adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md), [ADR-0094](../decisions/adr/0094-close-iteration-3-and-plan-a-fix-round.md), [ADR-0095](../decisions/adr/0095-run-the-macos-ci-locally.md), [ADR-0096](../decisions/adr/0096-answer-iteration-3s-open-questions.md), [ADR-0099](../decisions/adr/0099-postpone-the-third-window-drawable.md).

## Decisions of 2026-12-10 (fix round after iteration 3, ahead and behind)

Now in: [ADR-0097](../decisions/adr/0097-count-ahead-and-behind-in-batches.md).

## Decision of 2026-12-10 (fix round after iteration 3): the GPUI pin

Now in: [ADR-0098](../decisions/adr/0098-move-the-gpui-pin-past-the-display-sleep-fix.md).

## Decisions of 2026-12-10 (fix round after iteration 3): the third window drawable

Now in: [ADR-0099](../decisions/adr/0099-postpone-the-third-window-drawable.md).

## Decisions of 2026-12-10 (interview for iteration 4): gates, tabs, saving, matcher

Now in: [ADR-0016](../decisions/adr/0016-support-apple-silicon-macs-and-windows-x64-and-arm64.md), [ADR-0095](../decisions/adr/0095-run-the-macos-ci-locally.md), [ADR-0099](../decisions/adr/0099-postpone-the-third-window-drawable.md), [ADR-0100](../decisions/adr/0100-lift-the-gates-to-350-ms-and-120-mb.md), [ADR-0101](../decisions/adr/0101-keep-background-tabs-loaded.md), [ADR-0102](../decisions/adr/0102-save-the-session-in-one-small-text-file.md), [ADR-0103](../decisions/adr/0103-use-nucleo-matcher-without-rayon.md), [ADR-0104](../decisions/adr/0104-search-the-subject-the-author-and-the-hash.md), [ADR-0110](../decisions/adr/0110-keep-an-unreadable-settings-file-as-a-backup.md).

## Decision of 2026-12-10 (iteration 4, package 8): the finder's matcher

Now in: [ADR-0103](../decisions/adr/0103-use-nucleo-matcher-without-rayon.md).

## Decisions of 2026-12-11 (fix round after iteration 4): versions, tags and releases

Now in: [ADR-0106](../decisions/adr/0106-version-the-product-from-0-4-0.md), [ADR-0107](../decisions/adr/0107-release-by-pushing-a-version-tag.md).

## Decisions of 2026-12-11 (interview for iteration 5): file history and blame

Now in: [ADR-0099](../decisions/adr/0099-postpone-the-third-window-drawable.md), [ADR-0106](../decisions/adr/0106-version-the-product-from-0-4-0.md), [ADR-0108](../decisions/adr/0108-read-a-files-history-with-git-log-follow.md), [ADR-0109](../decisions/adr/0109-stream-blame-with-git-blame-incremental.md), [ADR-0110](../decisions/adr/0110-keep-an-unreadable-settings-file-as-a-backup.md), [ADR-0111](../decisions/adr/0111-force-the-native-windows-title-bar-dark.md), [ADR-0112](../decisions/adr/0112-record-file-history-and-blame-figures-without-gating.md).

## Iteration 5: the native title bar on Windows

Now in: [ADR-0111](../decisions/adr/0111-force-the-native-windows-title-bar-dark.md), [The native title bar on Windows](notes/windows-title-bar.md).

## Blame in the core (iteration 5, package 3)

Now in: [Blame in the core](notes/blame-core.md).

## Iteration 5 (package 2): the file history runs

Now in: [The file history runs](notes/file-history-runs.md).

## Iteration 5 (package 5): the file history screen

Now in: [The file history screen](notes/file-history-screen.md).

## Iteration 5 (package 6): the File view and the blame gutter

Now in: [The File view and the blame gutter](notes/file-view-and-blame-gutter.md).

## Iteration 5 (package 4): the "Uncommitted changes" row of the file history

Now in: [The "Uncommitted changes" row of the file history](notes/uncommitted-row.md).

## Iteration 5 (package 8): the right-click menu on a file

Now in: [The right-click menu on a file](notes/file-context-menu.md).

## Fix round 0.5.1 (package 3): the shared divider and the saved layout

Now in: [ADR-0113](../decisions/adr/0113-give-each-saved-size-exactly-one-settings-key.md), [The shared divider and the saved layout](notes/divider-and-saved-layout.md).

## Fix round 0.5.1 (package 4): the side panels

Now in: [The side panels](notes/side-panels.md).

## Decisions of 2026-12-13: the documentation push

Now in: [ADR-0114](../decisions/adr/0114-rewrite-the-readme-for-a-newcomer.md), [ADR-0115](../decisions/adr/0115-write-in-a-confident-plain-voice.md), [ADR-0116](../decisions/adr/0116-link-technical-detail-from-the-readme.md), [ADR-0117](../decisions/adr/0117-show-more-pictures-of-the-application.md), [ADR-0118](../decisions/adr/0118-publish-a-documentation-site-with-mkdocs.md), [ADR-0119](../decisions/adr/0119-record-one-numbered-record-per-decision.md), [ADR-0120](../decisions/adr/0120-draw-diagrams-in-mermaid-with-a-few-svg-pictures.md), [ADR-0121](../decisions/adr/0121-move-documents-freely-and-lose-nothing.md), [ADR-0122](../decisions/adr/0122-give-the-technical-pages-a-high-level-of-detail.md).
