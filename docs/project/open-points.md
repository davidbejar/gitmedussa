# Open points and proposals

This page holds the table of open points and proposals of the original roadmap, kept whole: what was settled in each interview, what is still open, and where each point gets settled. It is for the maintainer and for anyone who wants to know why a choice was made. The terms PROPOSAL and TO VERIFY used in it are explained first.

*Section names in the tables, such as "Iteration 3 outcome", refer to the pages of the [list of iterations](iterations/index.md); the [source map](roadmap-source-map.md) says where each old section went.*

## How the plan speaks

Written on 2026-12-03 from an interview with the maintainer. It follows the
[architecture decisions](../decisions/index.md) and the approved
[design](../decisions/design/index.md), and it says in what order the product is built and how each stretch
of work runs.

Two words are used with care. A **PROPOSAL** is something this document suggests and the maintainer
has not confirmed. **TO VERIFY** marks a fact reported to us that nobody has checked yet. The last
section collects both, with the place where each gets settled.

## Open points and proposals

Settled in iteration 0:

| Point | Settled as | Where |
|---|---|---|
| Benchmark results location | Under `docs/benchmarks/` | [docs/benchmarks/](../benchmarks/README.md) |
| Shared or separate cargo build cache between worktrees | Separate per worktree | [parallel-work.md](../development/parallel-work.md) |
| The Zed GPUI test skill's licence | Allowed vendoring (GPL-3.0-or-later, inferred from the repository's statements) | [agent-tooling.md](../development/agent-tooling.md) |
| The rust-analyzer plugin command | Confirmed by reading, not yet run. Installing it is the maintainer's step: `rustup component add rust-analyzer`, then `/plugin install rust-analyzer-lsp@claude-plugins-official` at user scope | [agent-tooling.md](../development/agent-tooling.md) |
| `gpui-component` pins `gpui-pre =0.3.15` | Verified | `spikes/trial-gpui-component/NOTES.md` |
| Windows ARM64 support of the installer tool | The ARM64 setup installs and uninstalls on a native ARM64 CI runner | [packaging.md](../development/packaging.md) |

Settled before iteration 1 (the interview of 2026-12-04):

| Point | Settled as | Where |
|---|---|---|
| Adopt the component library or build our own parts | Built by us on Zed's GPUI; `gpui-component` is not adopted | [architecture decisions](../decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md) |
| The GPUI pin | Stays on Zed commit `7ac54b354902618be46dccf90c06edffdf0b87dd`; moved on 2026-12-10 to `0b8d056a5f11bb26f25ab3370523102612b20d84` (fix round after iteration 3) | [architecture decisions](../decisions/adr/0098-move-the-gpui-pin-past-the-display-sleep-fix.md) |
| Writing to a repository in milestone 1 | Never. A missing commit-graph file means a slower load and, for a history of 10,000 commits or more (the maintainer's decision of 2026-12-05), a hint with the Git command | [architecture decisions](../decisions/adr/0041-never-write-into-a-repository-in-milestone-1.md) |
| When the long-lived `git` process is built | Iteration 2, with its first user | [architecture decisions](../decisions/adr/0042-build-the-long-lived-git-process-in-iteration-2.md) |
| Exceptions to test-first | Code that GPUI's test platform cannot observe, listed in each end-of-iteration report | [CLAUDE.md](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md) |
| Commit order, avatars, how a repository is opened, what the iteration 1 window draws | See the design decisions | [design decisions](../decisions/design/index.md) |

Settled in the interview of 2026-12-08:

| Point | Settled as | Where |
|---|---|---|
| Minimum Git version | Stays 2.31.0, confirmed (the engine's use of `GIT_CONFIG_COUNT` means it cannot go lower) | [architecture decisions](../decisions/adr/0089-require-git-2-31-0.md) |
| Git engine environment rule | Git inherits the environment except every `GIT_*` variable and the pager and editor variables, which are removed; gitMedussa then sets its own fixed ones | [architecture decisions](../decisions/adr/0088-strip-git-variables-from-gits-environment.md) |
| Git time-out for the user's command | Loading a large history is not cut off while rows keep arriving; only 30 seconds without any output asks the question | [architecture decisions](../decisions/adr/0068-ask-the-user-after-30-seconds-of-git-silence.md) |
| Git time-out for an automatic refresh | Stopped after 45 seconds without output; retried once after a pause of 3 minutes; then nothing until the next change on disk or a manual Refresh | [architecture decisions](../decisions/adr/0069-stop-a-silent-refresh-after-45-seconds.md) |

Settled in the interview of 2027-01-01 (iteration 7, version 0.7.0). The plan is on the [Iteration 7](iterations/iteration-7.md) page. It is in progress on the branch `iteration/7-files-zoom-copy`; its features are not built yet.

| Point | Settled as | Where |
|---|---|---|
| The parked points of iteration 6 and fix round 0.6.1 | Some change in 0.7.0; the others stay as built | [Iteration 7](iterations/iteration-7.md); [DES-0168](../decisions/design/0168-parked-points-kept-as-built.md) |
| The known interface faults of 0.6.x | Six, and the avatar tooltip at 125 % and 175 %, are to be fixed in 0.7.0. The snake head in the narrow graph and the 1-point lines stay known issues | [Iteration 7](iterations/iteration-7.md) |
| The timing-sensitive tests | To be stabilised in 0.7.0. Package P2 is merged: tests wait for the event they need. Whether its looser limits are acceptable is open (below) | [Iteration 7](iterations/iteration-7.md) |
| The older open rows of iterations 2 to 5 in the tables of this page | "In a fix round 0.7.1". They stay open until they are asked then | [Roadmap](roadmap.md) |

Still open, for the maintainer:

| Point | Where it gets settled |
|---|---|
| Syntax colouring in diffs: which later milestone, and whether it fits the memory budget | After milestone 1 |
| PROPOSAL, in use: crate layout (`gitmedussa-core`, `gitmedussa`) | The maintainer confirms |
| PROPOSAL, in use: macOS bundle identifier `io.github.davidbejar.gitmedussa` (minimum macOS is decided: 27.0, 2026-12-05) | The maintainer confirms |
| PROPOSAL, in use: Windows installer technology, Inno Setup 6, chosen by package d | The maintainer confirms |
| PROPOSAL, in use: graph layout switch and benchmark window rules (see the [architecture decisions](../decisions/adr/source-map.md#proposal-in-use-graph-layout-and-benchmark-window-rules)) | The maintainer confirms |
| The app icon's tile | The maintainer |
| PROPOSAL: the model, effort and reviewer for each package | Each iteration's explanation |
| Command palette in iteration 4: commands the app can do, plus the mockup's write commands greyed out | DECIDED 2026-12-10 ("Same, plus writes greyed out"); see Iteration 4 |

Raised by the maintainer after trying iteration 1 (2026-12-04):

| Point | State | Where |
|---|---|---|
| Copy button on the commit-graph hint | In iteration 2 (decided 2026-12-04) | Iteration 2 above |
| Letting gitMedussa run `git commit-graph write --reachable` itself, from a button on the hint | DECIDED 2026-12-04: no. Copy button only; milestone 1 stays read-only. | [architecture decisions](../decisions/adr/0041-never-write-into-a-repository-in-milestone-1.md) |
| The Windows program has no embedded icon: the Start menu, the taskbar and the title bar show a generic icon. The installer file has the icon, the executable does not (there is no Windows resource build step), and the CI smoke test only checks that the shortcut exists. Wrong since iteration 0. | DECIDED 2026-12-04: fix in iteration 2 (embed `packaging/icons/gitmedussa.ico` in the executable; add a check to the Windows smoke test). | Iteration 2 above |
| A repository that is open cannot be swapped for another: the folder picker is reachable only from the welcome screen and from the error messages, so the maintainer had to quit and start again. | DECIDED 2026-12-04: iteration 2, with File > Open Repository, Cmd+O / Ctrl+O, the "+" beside the tab and Close repository. Tabs come in iteration 4. | Iterations 2 and 4 above |
| The WIP row is always drawn, on a clean repository too, because iteration 1 runs no Git command for it. It is not joined to the `HEAD` commit by a line, and its dashed node can pass for a loading spinner. | DECIDED 2026-12-06: iteration 3. The row is drawn only when the repository has uncommitted changes, is joined to `HEAD` by a dashed line, and its node is a hollow ring (a solid outlined circle with an empty centre in the lane colour). BUILT in iteration 3 (packages 7 and 7b). | Iteration 3 outcome |
| The left panel counts (local, remote, stashes, tags) show 0. | BUILT in iteration 3 (packages 4, 5 and 5b), with real counts | Iteration 3 outcome |
| Commit messages are cut short beside empty space, in the compact and in the six-column layout: the graph column is sized for the widest point of the whole history, and the branch and tag column keeps its width when mostly empty. | DECIDED 2026-12-04: after milestone 1, not iteration 2. | After milestone 1 |
| Lanes are wider than needed: a side branch takes a new lane when another lane ends on that same row (no lane compaction). | DECIDED 2026-12-04: after milestone 1, not iteration 2 (reuse a lane that ends on the same row). | After milestone 1 |

Raised by the maintainer after trying the iteration 2 fix round (2026-12-06):

| Point | State | Where |
|---|---|---|
| In the hash column, at the default width the seventh character wraps onto a second line | In iteration 3 (decided 2026-12-06): the cell never wraps and the default width fits seven characters. BUILT (package 6) | Iteration 3 outcome |
| The work-in-progress row always shows | Settled and BUILT in iteration 3: it shows only when there are uncommitted changes | Iteration 3 outcome |
| TO VERIFY: whether `git status` itself runs a repository's filters for some files | SETTLED by package 2: yes, for some files; the safe runs prevent it | Iteration 3 outcome; [architecture decisions](../decisions/adr/0076-switch-off-every-filter-driver-for-working-file-reads.md) |
| TO VERIFY: how older stashes are listed safely, since the safe command builder refuses `stash` and `reflog` today | SETTLED by package 2 (a safe `log -g`); reftable repositories and the record rule by package F | Iteration 3 outcome; [architecture decisions](../decisions/adr/0077-read-stashes-with-a-typed-log-run.md) |

Raised during iteration 2 (2026-12-05), carried forward. None needs a decision before iteration 3,
except the proposals, which the maintainer confirms or changes.

| Point | State | Where |
|---|---|---|
| PROPOSAL, in use: the diff library, limits, Myers switch and forced-load refusal, two `diff-tree` runs, the 100 ms stall rule, and the other assumptions listed in the iteration 2 outcome | The maintainer confirms | Iteration 2 outcome; [architecture decisions](../decisions/adr/source-map.md#proposal-in-use-iteration-2-diff-and-details-choices) |
| PROPOSAL, in use: horizontal scrolling in the diff view, where the mockup wraps lines; fonts Menlo and Consolas | The maintainer decides. The scrolling came from a brief error | Iteration 2 outcome; [DES-0032](../decisions/design/0032-diff-long-lines-scroll.md), [DES-0033](../decisions/design/0033-diff-fonts-menlo-consolas.md) |
| The one-column graph beside the diff is not built | BUILT in iteration 3 (package 9); the diff follows the selection (accepted 2026-12-08) | Iteration 3 outcome |
| The whole-file toggle converts in the background for large files; the reviewer recommends a synchronous conversion (about 1 ms at 1,000,000 lines) | Open | Iteration 2 outcome |
| After a large diff closes, the process footprint on macOS stays above its starting level: 27.1 MB before any diff and about 15, 22, then 26.5 MB above that after cycles, then flat (a review, 200,000-line file); 95.4 MB before and 97.5 to 122.8 MB closed (official benchmark, a different run) | DECIDED 2026-12-09: a known issue, nothing built; about 48 MB kept on macOS after a 200,000-line diff; Windows not measured, assumed smaller | [architecture decisions](../decisions/adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md) |
| A hung `git --version` or `git rev-parse` in the open step cannot be cancelled, and there is no timeout for a silent long-lived `git` | BUILT in iteration 3 (package 12) | Iteration 3 outcome; [architecture decisions](../decisions/adr/0068-ask-the-user-after-30-seconds-of-git-silence.md) |
| `DRAIN_LIMIT` (1 MiB) is an estimate | Open | `git/object_reader.rs` |
| The tests that check an old `git` process is gone run on Unix only | Open | Tests of the core |
| Working-tree diffs need protection against clean filters; showing signatures would start `gpg.program`; `stash` and `reflog` have no safe builder; the work-tree check and replacing `GIT_IMPLICIT_WORK_TREE` | BUILT in iteration 3 (packages 2 and 2b) | Iteration 3 outcome |
| The parent lookup scans the store (about 1.1 to 1.5 ms at 100,000 commits when the parent is not loaded) | Open | Iteration 2 outcome |
| Three small test gaps in the core worker: the tests cannot tell "cancel at once" from "cancel when stalled" for large reads and MD5 streams, and `release_file` cancelling a small read at once is untested | Open | `crates/gitmedussa-core/src/details/` |
| One test counts frees of a 1,009-byte block process-wide; timing tests in `diff_words.rs` now run in parallel | Iteration 4 (package 3): the count is per thread now (hardening; no failure was ever seen); the `diff_words.rs` bounds are 100 times or more above the measured times and stay | Tests |
| Many doc-comment lines are over 100 columns (about 50 in `crates`, among them `git/mod.rs:23` and `git/repo.rs:120`) | Comment lines in `.rs` files rewrapped in the iteration 3 close-out; some prose lines in `crates/README.md` and in other documents are still longer | `crates/` |
| The local toolchain lacks `libLLVM.dylib` (`rust-objcopy` warns on release builds) | Open; listed as a known issue in iteration 3, not fixed | Local setup |
| The orphan-check script (`tools/check-test-orphans.sh`) fails falsely when another test run is going on the same machine | Fixed in iteration 4 (package 3): it counts only fixtures whose test binary is gone | `tools/` |
| After reopening a repository, focus was seen not on the graph in a test rig. Not caused by this iteration; unresolved | Open | Iteration 2 outcome |
| Start-up and first rows were 4.9 to 12.8 % slower than in iteration 1 in the official run, inside the gates. The run started under a load average of 24.38. The cause is not investigated. The official attempt is not re-run | The maintainer chooses: accept, an unofficial re-check on a quiet machine, or investigate in iteration 3 | Iteration 2 outcome |
| Test-first slips of iteration 2 (packages 2, 4, 7, 8, 9, 10 and 12) | The maintainer decides whether they stand | Iteration 2 outcome |

Raised during iteration 3 (2026-12-09). The full wording, with the working choice of each, is in
the open questions of the iteration 3 outcome. None is a decision.

| Point | State | Where |
|---|---|---|
| The official benchmark | Done: attempt 1 passed all three gates; the refs data set run is recorded, not gated. The idle memory risk (98.3 to 102.9 MB after refreshes) did not show; the maintainer on 2026-12-09: "I am currently ok with this, let's see if this becomes a problem later." | Iteration 3 outcome |
| The recorded measurements of package 14b | Done: two recorded-only runs, recorded and not gated | Iteration 3 outcome |
| Package I: the third window drawing buffer (about 16 MB) | DECIDED 2026-12-10: moved to iteration 5. "Postpone it to iteration 5, hopefully by then there's something in the discussion, otherwise we reconsider between options 1, 2 and 3, or others" (1: measure only; 2: measure, then patch our GPUI pin if clean; 3: drop it). Before this it was owed to iteration 4 (decided 2026-12-09: "Iteration 4."). The idle memory gate no longer waits for it: lifted to 120 MB ("Lift to 120 MB now") | [GPUI third drawable](../research/gpui-third-drawable.md); iteration 5 |
| The open questions of iteration 3 | Answered 2026-12-09, all but the items listed as not asked and as still open. The fix round after iteration 3 was explained and run on 2026-12-10 | Iteration 3 outcome; Iteration 3 fix round outcome |
| The snake-head idea for the work-in-progress marker | BUILT in the fix round after iteration 3 (the maintainer moved it forward on 2026-12-10); placement, size and look are in the design decisions. Open: how it looks by eye on both platforms | Iteration 3 fix round outcome |
| The watcher pick rule ("lower idle memory wins; within 1 MB, fewer dependencies"), native calls picked; Windows not measured | Confirmed 2026-12-09: "Rule and pick stand" | Iteration 3 outcome; [watcher comparison](../architecture/watcher-comparison.md) |
| The pinned GPUI sits before an upstream fix for a window that can stop drawing after an external display sleeps and wakes | Decided 2026-12-09: move the pin in the fix round, with the full tests, without an extra benchmark run. (Note: superseded on 2026-12-10: the pin move is now a larger package with a benchmark before and after.) | Iteration 3 outcome |
| Watcher and refresh working choices of packages B, C, D, 11, E and H, and the stash choices of package F | Answered 2026-12-09, item by item (see the answers table); some changes are candidates for the fix round | Iteration 3 outcome |
| Four commits of package C's branch hold a stray file that Windows cannot check out | Answered 2026-12-09: "Merge as usual". A known oddity of the history, nothing rewritten | Iteration 3 outcome |
| `MainView::set_scope` does not notify | Open, not fixed | Iteration 3 outcome |
| Windows: nothing in iteration 3 was measured or tried by hand on a real Windows machine | The maintainer tried it on 2026-12-10 (see Iteration 4); the rest stays open: "will try after we merge iteration 3, we may add a bug fixing round before iteration 4." | Iteration 3 outcome |
| Three flaky test candidates with no owner | Investigated in iteration 4 (package 3): two fixed with a confirmed cause, one changed on a probable cause, the Windows ARM64 fault unexplained; see the flaky test list above | Iteration 3 outcome |
| The fix round after iteration 3: points for the maintainer (snake lanes, panel layout and edge cases, working choices) | Open; listed once in the fix round outcome, as is the list of leftovers carried forward | Iteration 3 fix round outcome |
| Recents counting the open tabs | Open; not in iteration 5 (decided 2026-12-11) | Iteration 5 interview |
| The third window buffer (package I) | Postponed again on 2026-12-11; the upstream discussion (zed-industries/zed, discussion 68093) had no reply that day. To be looked at again when the review iterations are planned (from the text of the chosen option, "Postpone again, not in iteration 5"). The benchmark reports the window-buffer memory in iteration 5. On 2026-12-29: still open. The discussion had no reply; `setMaximumDrawableCount(3)` is still a literal in the new GPUI repository; gpui issue 13 (the same topic) was closed on 2026-12-10 as "not planned in the short term". Round 0.6.2 measures only ("Yes, measure only"): no patch, no upstream post. On 2026-12-30, after the measurement, the maintainer asked for a new upstream discussion; keeping the third drawable or limiting it stayed open. Later on 2026-12-30 it was accepted as it is for round 0.6.2 ("1. is fine."), which is not a decision never to limit it ([ADR-0099](../decisions/adr/0099-postpone-the-third-window-drawable.md)) | [GPUI third drawable](../research/gpui-third-drawable.md); [Round 0.6.2](iterations/round-0-6-2.md) |
| Windows hand tests of the fix round (close and quit, glyph edges, right-to-left text, emoji, layout, tooltips on scroll, menu items, display sleep and wake, the strip, the snake) | Partly tried on 2026-12-11 (with 0.4.1): search, the tab name, and a look at two display scales from two screenshots. Still open: close and quit leaving no process, right-to-left and emoji text, display sleep and wake, and Stop killing `git.exe`; the rest of the list was not reported | Iteration 3 fix round outcome; Iteration 4 fix round outcome |

Raised when round 0.6.2 was opened (2026-12-29). Neither is a decision.

| Point | State | Where |
|---|---|---|
| Which commit of zed-industries/gpui is pinned | Settled: `8033604e6b36262fd4548998ff5d0091d824ff37`, dated 2026-12-29 (package P3) | [Round 0.6.2](iterations/round-0-6-2.md) |
| The baseline on the old pin already reads 9.5 % above 0.6.1 on the worst first-rows launch (241 against 220 ms; 9.7 % from the unrounded values), close to the "Over 10 % worse on any" line | Answered 2027-01-01: "Same-day baseline, medians". Applies to later rounds; the gates do not change | [Round 0.6.2](iterations/round-0-6-2.md) |

Raised by the benchmark after the move of round 0.6.2 (2026-12-30). Not a decision.

| Point | State | Where |
|---|---|---|
| After the GPUI move every idle reading with a repository loaded holds a third window drawable, and idle memory reads 17 % above 0.6.1 (94.0 against 80.1 MB, worst runs). Whether decision 9's clause "The third drawable level is read apart and does not trigger this alone" covers this | Answered 2026-12-30: "1. is fine." The main agent's reading that the stop rule did not fire is accepted for this round; the clause is not reworded. (The earlier "lets continue" had not answered this) | [Round 0.6.2](iterations/round-0-6-2.md) |

Raised at the close of round 0.6.2 (2026-12-30). None is a decision. The full wording is in the open questions of the round's outcome.

| Point | State | Where |
|---|---|---|
| Keep the third window drawable (about 94 MB idle with a repository, 17 % above 0.6.1), or try to limit it? | Answered 2026-12-30: "1. is fine." Accepted as it is for this round; not a decision never to limit it. The maintainer's "we need to relook at the extra window buffer" and the upstream discussion still stand | [Round 0.6.2](iterations/round-0-6-2.md) |
| The upstream discussion about the third drawable: the text is ready | Owed by the maintainer, who posts it ("I post it myself", 2026-12-30). On 2027-01-01: "Not posted, stays owed"; no date, does not block 0.7.0 | [Round 0.6.2](iterations/round-0-6-2.md) |
| Idle memory with three tabs is 121.6 to 121.8 MB against about 107 MB, above the 120 MB of the idle gate. Acceptable? | Answered 2026-12-30: "2. it is fine." Recorded, not gated | [Round 0.6.2](iterations/round-0-6-2.md) |
| The new Parent label position and the narrower text | Accepted for now (2026-12-30). Settled on 2026-12-31 by the main agent's reading: the maintainer's manual test of 0.6.2 passed ("Manual tests passed, I didn't notice anything out of ordinary.") | [Round 0.6.2](iterations/round-0-6-2.md) |
| A picture from the changed screenshot rig compared with a published one | Owed in 0.7.0 (2027-01-01: "With 0.7.0's pictures"); a rig fault found then is fixed in 0.7.0 | [Round 0.6.2](iterations/round-0-6-2.md) |
| `md-5`: confirm 0.11.0 (GPUI's lock file has it only for a Linux feature that is off here; it is also the latest release), or go back to 0.10.6? | Answered 2026-12-30: "5. I don't understand why this is even a question. What am I missing ? it meets the criteria we set at the start, right?" Both rules give 0.11.0, so it stands; closed. The question arose from the main agent's brief being narrower than the maintainer's decision, not from doubt about the result | [Round 0.6.2](iterations/round-0-6-2.md) |
| Try `windows-sys` 0.101.0 in a later round? It stays at 0.61.2 | Answered 2026-12-30: "windows-sys again not sure why this is a question, we agreed to keep gpui dependencies as they are, and only challenging up those that are not from gpui." It stays at 0.61.2, GPUI's version; closed. The question arose from the main agent listing it, not from doubt. A second `windows-sys`, 0.101.0, is in the Windows test build only | [Round 0.6.2](iterations/round-0-6-2.md) |
| Shaders: keep `runtime_shaders`, or take prebuilt Metal shaders through `GPUI_SHADERS_DIR`? | Closed, answered 2026-12-31: "1. keep runtime shaders and close open point. I don't see it worth." The cold start is not measured | [Round 0.6.2](iterations/round-0-6-2.md); [the comparison](../benchmarks/shaders-comparison.md) |
| The baseline on unchanged 0.6.1 code read 9.7 % above the recorded first-rows figure; the scroll figures of the two GPUI versions are not strictly comparable (deferred frames); the longest frame of the 300 s scroll is 41.6 against 37.6 ms. How are they read? | Answered 2027-01-01. Baseline: "Same-day baseline, medians". Scroll frames: "New series from 0.6.2" | [Round 0.6.2](iterations/round-0-6-2.md) |
| Windows was checked by CI only: the window border at 125, 150 and 175 %, Windows 10, a taskbar at the top or left (another start position than 0.6.1), small displays; keep or remove the one-time resize `keep_content_size`? | Answered 2027-01-01: "Keep until seen on Windows". Still not seen on a screen; the resize stays until it is, and the cases are listed as known limits | [Round 0.6.2](iterations/round-0-6-2.md) |
| The benchmark's `window_problem` check compares in points on Windows | Answered 2027-01-01: "When Windows benchmarking is planned". Left; to fix first if a benchmark is ever run on Windows | [Round 0.6.2](iterations/round-0-6-2.md) |
| The `gpui-test` skill's licence is treated as Apache-2.0 from the repository's statements | Closed, answered 2027-01-01: "Accept as it is" | [Round 0.6.2](iterations/round-0-6-2.md) |
| Fresh releases in the shipped set (`flate2` 1.2.0, `bitflags` 2.13.3, `thiserror` 2.0.27): diffs read, judged harmless | Closed, answered 2027-01-01: "Accept, read diffs as now". In future rounds a fresh release is taken only after a subagent has read its diff and the review confirms it | [Round 0.6.2](iterations/round-0-6-2.md) |
| `unicode-properties` now also carries the Unicode-3.0 licence (in no build of the three shipped targets; listed in `Cargo.lock` only) | Answered 2027-01-01: "Accept, list it in notices". Named if a third-party notices file is made; how that file treats a crate that is not shipped is to be settled in 0.7.0. Settled later on 2027-01-01: the notices file covers shipped crates only, and build-only crates are named in the docs ([ADR-0134](../decisions/adr/0134-third-party-notices-file.md)) | [Round 0.6.2](iterations/round-0-6-2.md) |
| No third-party notices file in the installers and no advisory check (`cargo deny`) in CI. A later round? | Decided 2027-01-01: "Both, in 0.7.0". Designed later on 2027-01-01 ([ADR-0134](../decisions/adr/0134-third-party-notices-file.md), [ADR-0135](../decisions/adr/0135-check-licences-and-advisories-with-cargo-deny.md)). Built and merged as package P8 on `iteration/7-files-zoom-copy`; not yet released | [Round 0.6.2](iterations/round-0-6-2.md); [roadmap](roadmap.md) |
| The generated benchmark tables show a bare PASS for 0.6.2 idle and the idle chart caption does not explain the rise; change the generator? | Decided 2027-01-01: "Add a note to chart and table", built "In 0.7.0". Built in package P9a: a mark in the chart and the table with the text under both, and beside it the same-day baseline tooling. The same-day baseline run itself (0.6.2 beside 0.7.0) is still owed and comes with the 0.7.0 benchmark | [Round 0.6.2](iterations/round-0-6-2.md); [roadmap](roadmap.md) |
| The workspace is on Rust edition 2021, GPUI on 2024 | Answered 2026-12-30: "Rust edition 2024 for 0.7.0." Work owed in 0.7.0; not part of round 0.6.2. On 2027-01-01: the first code package of 0.7.0 ([ADR-0133](../decisions/adr/0133-rust-edition-2024-first-package-of-0-7-0.md)). Built as package P1 on 2027-01-01 | [Round 0.6.2](iterations/round-0-6-2.md); [roadmap](roadmap.md) |
| `tests/diff_real.rs` line 79 may be flaky on the macOS CI | Answered 2027-01-01: "Watch only". If it fails again it is recorded and then looked into. (Package P2 left this wait as it was and raised two other limits in the same file from 10 s to 120 s: the wait in `wait_for_cat_files` and one inside the test `a_real_file_diff_opens_shows_its_lines_computes_an_md5_and_leaves_nothing_behind`) | [Round 0.6.2](iterations/round-0-6-2.md) |
| Process: merge commits `37564a59`, `89af7747` and `1963e456` lack a `Co-Authored-By` line; test-first reported as not kept for `add_title_bar` | The maintainer decides whether these stand | [Round 0.6.2](iterations/round-0-6-2.md) |
| The test window context leaks on purpose and reads `App::debug_state()` | Answered 2027-01-01: "Accept, recheck at each pin move" | [Round 0.6.2](iterations/round-0-6-2.md) |
| Older pages still say "not released" or "waits for the merge" for released rounds (0.5.0 to 0.6.1) | Settled: "Yes, 3 and 4 should be fixed, before we do 0.7.0"; corrected on 2027-01-01 | [Round 0.6.2](iterations/round-0-6-2.md) |

Raised during iteration 7 (2027-01-01): seven questions, on zoom (two), long names in the row menu, unreachable commits and tags, right-click and selection, Shift ranges, and files that may run. All were answered on 2027-01-01; [Iteration 7](iterations/iteration-7.md#open-questions-for-the-maintainer) says where each answer is recorded.

Of the other questions of the iteration in the table below, the one on let chains is answered and the rest are open.

| Point | State | Where |
|---|---|---|
| Whether the zoom level is still shown briefly when it changes, now that the status bar is to show it | Open | [Iteration 7](iterations/iteration-7.md#open-questions-for-the-maintainer) |
| 2027-01-02: package P2 left some test limits looser than before: the watcher thread slack (2 to 10, macOS only), drop bounds (50 to 150 ms), `PROMPT` and one like it (3 to 30 s), two waits of the details worker's test (5 to 30 s), a healthy reader's drop (2 to 5 s), the pump's short wait (300 ms to 2 s), the tracking batches' budget (1.5 to 6 s), longer silence periods (1 to 2 s, 2 to 4 s, 3 to 6 s) with only the silent command answered "Stop", the left panel silence test without the product's 3 s budget, the real `pause` test accepting a signal after resume, and safety-net waits of 30, 60 or 120 s. Windows had one CI pass on each runner for the merged code, and the P2 reviewer reported no runs under load; the five silence tests are Unix only, as before. Acceptable? | Open | [Iteration 7](iterations/iteration-7.md#work-packages-planned) |
| 2027-01-02, nothing hidden: the main agent's conservative choice for wave 1 is that every commit shows as today | Open until the maintainer answers | [Iteration 7](iterations/iteration-7.md#open-questions-for-the-maintainer) |
| 2027-01-02, a saved window size larger than the screen: the main agent's conservative choice is to reduce it to fit, and not to remember a maximised state | Open until the maintainer answers | [Iteration 7](iterations/iteration-7.md#open-questions-for-the-maintainer) |
| 2027-01-02, tags in package P5: the main agent's conservative choice is that they reach no menu, eye or count until P14, and the existing controls stay as today | Open until the maintainer answers | [Iteration 7](iterations/iteration-7.md#open-questions-for-the-maintainer) |
| Edition 2024 allows let chains (`if let .. && ..`), and Clippy asks for them at 52 places. Adopt them, or keep the lint `collapsible_if` off? | Closed, answered 2027-01-01: rewrite the places and turn the lint back on, before the feature packages. Built in package P1b: 54 places, 2 of them in code that only Windows builds see; the lint setting is removed | [ADR-0133](../decisions/adr/0133-rust-edition-2024-first-package-of-0-7-0.md#later-decision-2027-01-01) |

On 2027-01-01 the maintainer said yes to naming 0.7.1: the Versions section of `CLAUDE.md` now names 0.7.1 as the fix round after 0.7.0.
