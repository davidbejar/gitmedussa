# Iteration 4 fix round (0.4.1)

The fix round of iteration 4 (version 0.4.1, 2026-12-11) gave the product versions and a way to release them, and fixed three things found after iteration 4. This page holds its plan and its outcome report, whole.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


**Goal.** Give the product versions and a way to release them, and fix three things found after
iteration 4.

**Go.** The maintainer gave the go on 2026-12-11. The round runs on the branch `iteration/4-fixes`,
cut from main at `e7dfba7` (the merge of pull request #25, version 0.4.0). Work branches are
`it4f/<name>`, each in its own worktree. It ends with one pull request into main; the release of
0.4.1 follows only on the maintainer's word (see "How an iteration runs", step 11).

**Decisions of 2026-12-11.** The full record is in the
[architecture decisions](../../decisions/adr/source-map.md#decisions-of-2026-12-11-fix-round-after-iteration-4-versions-tags-and-releases) and the [design decisions](../../decisions/design/index.md).

- Versions: iteration 4 is 0.4.0, this round is 0.4.1, milestone 1 will be 1.0.0. The version lives
  in the workspace version of `Cargo.toml`; the installers' file names follow it.
- Releases: from 0.4.1 on, each version gets a tag `v<version>` on main and a GitHub release with
  the three installers. `v0.4.0` has no release. A CI workflow runs when the tag is pushed. Every
  release below 1.0.0 is a pre-release with a note that the installers are unsigned.
- About: a card on the overlay layer with the logo, the name, "Version 0.4.1 (e7dfba7)" and a link
  to the repository; from the Mac's application menu and from a finder command on both systems.
- Search: two arrow buttons in the search box (previous and next match), a short count ("2/2") in a
  narrow window.
- Tabs: a loaded tab is saved with the repository's root folder, not the folder that was opened.

**Work packages.** Author and reviewer, model and effort. Merges are done by Haiku, low.

| # | Package | Author | Reviewer |
|---|---|---|---|
| 1 | Version | Sonnet, medium | Sonnet, medium |
| 2 | About dialog | Sonnet, high | Opus, medium |
| 3 | Search arrows | Sonnet, high | Sonnet, high |
| 4 | Tab root | Sonnet, high | Opus, medium |
| 5 | Release workflow | Opus, high | Opus, high |
| 6 | Documents | Sonnet, medium | Sonnet, medium |
| 7 | Close-out | Sonnet, medium | Sonnet, medium |

## Iteration 4 fix round outcome

Written on 2026-12-11. Updated on 2026-12-11 after the merge and the release (see "After the
merge" below). The maintainer gave the go on 2026-12-11. The round ran on the branch `iteration/4-fixes`, cut from `main` at
`e7dfba7`; every package was built on its own branch `it4f/<name>`, reviewed by a second subagent
and merged into it by a Haiku subagent at low effort. The tip before this close-out is `4726873`.
The tag `v0.4.0` (annotated, on `e7dfba7`) was created and pushed on the maintainer's word on
2026-12-11, without a release. The merge commits below are the first-parent merges of the branch,
checked against `git log --first-parent e7dfba7..origin/iteration/4-fixes`. The pull request
carries the tables of subagents and of working choices.

**What was built.** The merges, in order.

| Package | What it was | Merge |
|---|---|---|
| 6 | The documents for versions, tags and releases, About, search arrows and the saved root | `7a9c5a0` |
| 3 | Previous and next arrows inside the search box, shown only with matches; a short count ("k/n") in a narrow window | `f9728ba` |
| 1 | Version 0.4.1 in `Cargo.toml` and `Cargo.lock`; `build.rs` bakes the short commit into the build; `version_text()` gives "Version 0.4.1 (abc1234)" | `87d614c` |
| 4 | A loaded tab and its recent entry are saved as the repository's root, so a restored tab has the right name; a folder on the command line switches to the saved tab that holds it | `cf5398e` |
| 2 | The About card on the overlay layer, from the Mac application menu and the finder command "About gitMedussa" (runnable commands 16 to 17, all commands 28 to 29); the logo is painted from a table of 35 path elements; the release binary grew by 16,672 bytes | `d81b4c9` |
| 5 | `.github/workflows/release.yml`, `packaging/release/release.sh` and its test (150 checks against a fake `gh`); `package.yml` can be called by the release workflow; `GITMEDUSSA_COMMIT` set in the Package and CI workflows | `4726873` |

Package 7 is this close-out. The CI Package run for the tip, 48750365060, and the CI run of the
package 5 tip were green on all three systems.

**After the merge (2026-12-11).**

- The maintainer merged pull request #26 into `main` on 2026-12-11 (merge commit `4e359d3`).
- Before the merge, GitHub code scanning raised three high alerts
  (`actions/cache-poisoning/poisonable-step`) on `package.yml`. They were fixed by the merge
  `aeb8396`: the Package workflow takes no `commit` input, and the release check and the build
  assert the checked-out commit. `tools/test_workflows.py` (20 tests) checks the workflow files for
  these safety rules.
- On the maintainer's word of 2026-12-11 the tag `v0.4.1` (annotated, on `4e359d3`) was pushed.
  The release workflow's first real run (run 48790206266) succeeded and published the pre-release
  "gitMedussa 0.4.1" with the `.dmg`, the two Windows setup files and `SHA256SUMS`.
- The maintainer tried 0.4.1 on the Mac and on Windows on 2026-12-11 and reported that search works
  on both and that the tab name works. Still untried on Windows: close and quit leaving no process,
  right-to-left and emoji text, display sleep and wake, and Stop killing `git.exe`.

**Defects found by the independent reviews, fixed before merging.**

- Package 1: a watched path that does not exist made cargo rerun the build script on every build;
  the first fix watched the nearest existing folder, and creating any unrelated branch then
  recompiled the crate. It now watches four files, each only when it exists.
- Package 2: the test of the version line compared `version_text()` with itself and never read what
  the card draws; the logo tests did not catch a wrong coordinate. The card now draws from one
  value kept at open, and the logo table is compared exactly with the SVG file.
- Package 4: no test ran the maintainer's scenario end to end; Retry rebuilt from the opened
  folder; a dead function was edited; and the package would have saved a git directory with a work
  tree elsewhere under the work tree, where git finds no repository. A flag from the core now keeps
  the opened folder for that case.
- Package 5: two safety lines at the publish moment had no test; nothing checked the release notes
  before publishing; and hardening: an explicit gate for release builds, no `${{ }}` inside any
  `run:` (this also closes a script-injection path in `package.yml` for pull requests from forks,
  read-only token, no secrets), the first-parent rule for "on main", timeouts, pinned actions.
- Package 3 was approved with no must-fix point.

**Benchmark: official attempt 1 of the round passed all three gates.** The run is on commit
`d81b4c9` (the tip before package 5, which changes no application code), clean working tree, on the
maintainer's Mac, dataset `synthetic-100k`. Summary:
[iteration-4-fixes/attempt-1-20261211T085024Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md).

| Gate | Limit | Fix round | Iteration 4 |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 250 ms, worst of 10 launches 279 ms: PASS | median 211, worst 225 |
| Idle memory | under 120 MB | median 94.5 MB, worst of 3 runs 94.8 MB: PASS | median 78.5, worst 79.2 |
| Memory growth after five minutes of scrolling | under 10% | 2.5 % (105.3 MB to 107.9 MB): PASS | 0.1 % |

The load average at the start was 9.73 (iteration 4: 6.71): other subagents had just finished
building and testing, and one merge ran during the run. The empty window to first frame was 226.0 ms
(iteration 4: 195.6); the scroll frame median stayed at 8.3 ms (p95 10.6 ms, p99 15.5 ms; 0.5 % of
35,228 frames over 16.67 ms). Search for a common word settled in a median of 151.6 ms; three tabs
idle used a median of 104.3 MB (worst 124.3 MB); first rows with restored tabs 215.4 ms.

Idle memory was 16 MB higher and first rows about 40 ms slower than in iteration 4, so a subagent
(Sonnet, high effort) measured the iteration 4 build (`e7dfba7`) against the fix round build
(`d81b4c9`), alternating on the same machine on the same day: 14 idle runs and 6 first-rows
launches each. There was no difference between the builds. The idle footprint is bimodal on both,
about 74 MB or about 90 to 94 MB, decided by 5 s after launch; each build was on the high level in
6 of 14 runs. The whole difference is IOSurface, one extra window drawable of about 16.6 MB: the
third-drawable effect of [the research note](../../research/gpui-third-drawable.md), which has the
evidence. First rows, alternating and unloaded: `e7dfba7` median 226 ms, `d81b4c9` median 215 ms;
under deliberate load 475 to 650 ms. Read as (inferred): the three high idle runs of the official
run were draws of the high state, and its slower first rows were the machine's load. Not
established: what decides whether a run reaches the third drawable, and why today's levels (74 and
90 MB) are about 4 MB under those of the official runs (78.5 and 94.5 MB). The remedy for the
memory is the buffer work postponed to iteration 5. Suggested, not built: report the IOSurface
total beside the footprint, or run enough idle repetitions to show both levels.

**Limits and open points.**

- Nothing of this round has been seen by eye and nothing has been tried on Windows: the About card
  and its painted logo, the Mac menu item, the search arrows and their accent, the short count. No
  screenshot was taken. CI builds and tests Windows x64 and ARM64.
- The release workflow has run only against a fake `gh` for the calls that write to GitHub (create
  the draft, delete drafts, publish). Its `check` job has never run on a real tag. The first real
  run is the release of 0.4.1 (it ran on 2026-12-11, see "After the merge"). A temporary rehearsal workflow ran once on the work branch, was
  removed, and left no release, draft or tag.
- Pre-releases never become "Latest", so the repository shows no latest release until 1.0.0.
- Package 1: with reflogs off and a branch stored only in `packed-refs`, the baked hash can be
  stale until a recompile. The logic of `build.rs` has no unit test; it was checked in a scratch
  repository. A source archive without git was not tried.
- Package 2: the test cannot read rendered text, so a card drawing other text of similar width
  would pass; the logo test skips SVG elements other than path and circle. The Mac menu item with
  the window minimised was not tried.
- Package 3: "narrow" is the graph's compact layout, so it depends on the dragged panel widths. An
  arrow click during an input-method composition steps where Enter would confirm it.
- Package 4: an already-saved subfolder tab keeps the wrong name until it has loaded once; a
  command-line path through a symlink or in another spelling can still give a second tab; Windows
  path spellings are untested; the command-line walk is synchronous on the main thread before the
  first frame and could block on a hung network volume.
- Not in this round, still open from iteration 4: settings replaced by defaults when the file
  cannot be read at start; recents counting the open tabs; full paths in the finder.
- Several tests were written after the code or without a separate Red commit (packages 3 and 4);
  the pull request lists them. Code written under the standing exception: `logo::paint`,
  `logo::mark`, the About card's styling and colours, and the drawing and colours of the two search
  arrows. Outside the exception and without unit tests: the logic of `build.rs` and the workflow
  YAML (checked with actionlint and by CI runs).
- The working choices of every package were taken without asking and are listed in the pull
  request for the maintainer to confirm or change. The repository settings named there (a tag
  ruleset for `v*`, immutable releases, pinned actions) are information, not a change.

