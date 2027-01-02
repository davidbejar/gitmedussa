# Round 0.6.2

Round 0.6.2 (report of 2026-12-30) is **built, benchmarked, merged and released**: the maintainer merged pull request 39 on 2026-12-31 (`main` `99a1b986`), and 0.6.2 was released that day (tag `v0.6.2`). It is the second round on iteration 6. It was decided on 2026-12-29 and the maintainer gave the go that day. It moves the product from its GPUI pin to a pinned commit of the new GPUI repository and upgrades the other dependencies. This page holds its scope, its packages and, at the close, its outcome report.

*Section names in this text, such as "Iteration 6", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*

**Goal.** Move to the new GPUI repository and the latest dependencies without changing any behaviour. Nothing new from GPUI is adopted.

**Scope.** Only the dependency move, cut from `main` after pull request 38 was merged as `d60fe50f` (version 0.6.1, tag `v0.6.1`, released on 2026-12-29). The round's branch is `iteration/6.2-gpui-move`.

**Decisions of 2026-12-29.** The full record, with the quoted words, is [ADR-0132](../../decisions/adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md). In short:

- **Version:** "0.6.2 after 0.6.1".
- **GPUI:** "Pinned commit of main" of [zed-industries/gpui](https://github.com/zed-industries/gpui), not the released 0.3.0.
- **Other dependencies:** every direct dependency goes to its latest version, major versions included, except `md-5` and `windows-sys` ("Match GPUI for these two").
- **Third window drawable:** "Yes, measure only". No patch, no upstream post.
- **Benchmark:** if it fails a gate or is clearly worse than 0.6.1, defined as "Over 10 % worse on any" of first rows, idle memory, scroll-frame p95 or p99, "Stop and report": the work stays on the round's branch, with no pull request into `main`, and the maintainer decides. The third drawable level is read apart and does not trigger this alone.
- **Pictures:** "Compare, retake what changed".
- **Windows:** "CI only".
- **Records:** "Inside the round's branch".

**Decisions of 2026-12-30.** The maintainer's words in conversation, after the benchmark and the picture comparison, began: "lets continue, we need to relook at the extra window buffer, open again a discussion in the right forum in github."

- **"lets continue":** the round goes on, with the third drawable as it is. Whether to keep it or to limit it in the product was not decided and stays open. (Later that day it was accepted for this round: outcome, question 1.)
- **The upstream discussion:** asked for again. This replaces "no upstream post" of 2026-12-29. Later that day: "i assume all is good so you post upstream". The review then found that GPUI's `CONTRIBUTING.md` asks people not to let a model hold the conversation. Asked through the question dialog how the text should be posted, the maintainer chose "I post it myself".
- **The rest of the message** answers four questions, on the label, the narrower text, the screenshot rig and the animations. It is quoted under "Pictures" below.

## Packages and staffing

As explained to the maintainer before the go.

| Package | What it is for | Writer; reviewer |
|---|---|---|
| P1 | These records | Sonnet, medium |
| P2 | Baseline benchmark on the current pin | Main agent |
| P3 | The pin move | Opus, high; Opus, high |
| P4 | The other dependencies, one upgrade per commit | Opus, high; Opus, high |
| P5 | The `gpui-rules` skill rechecked against the new pin | Opus, high; Opus, high |
| P6 | Benchmark after the move | Main agent |
| P7 | Third drawable probe | Sonnet, high; Sonnet, medium |
| P8 | Pictures compared, changed ones retaken | Sonnet, high; Sonnet, medium |
| P9 | Close | Sonnet, medium; Sonnet, medium |

## Benchmark before and after the move (P2, P6)

Both runs are official, on the maintainer's Mac (MacBook Pro, M1 Pro), dataset `synthetic-100k`, working tree clean.

- **Baseline (P2):** commit `d60fe50faf`, started 2026-12-29 at 22:54 UTC. Summary: [iteration-6.2-baseline/attempt-1-20261229T225425Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md).
- **After the move (P6):** commit `4fcd30bf98`, started 2026-12-30 at 05:21 UTC, on mains power, attempt 1. Summary: [iteration-6.2/attempt-1-20261230T052105Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md). The version was not yet set to 0.6.2 when the run was made, so the run's files say 0.6.1; the performance tables name it 0.6.2 after the round.

| Figure | Limit of the gate | 0.6.1 (recorded run of 2026-12-21) | Baseline | After the move |
|---|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 197, worst 220 | median 205 ms, worst of 10 launches 241 ms: PASS | median 197 ms, worst 228 ms: PASS |
| Idle memory | under 120 MB | median 79.8, worst 80.1 | median 79.1 MB, worst of 3 runs 79.7 MB: PASS | median 93.9 MB, worst 94.0 MB: within the limit, 17 % above 0.6.1 (see below) |
| Idle memory without the window buffers, worst run | not a gate | 46.8 MB | 46.4 MB | 44.1 MB |
| Memory growth after five minutes of scrolling | under 10% | -4.9 % | 3.0 % (107.4 MB to 110.5 MB): PASS | -4.1 % (107.8 MB to 103.4 MB): PASS |
| Scroll frames, p95 (median of 5 launches of 90 s) | not a gate | 10.1 ms | 10.9 ms | 9.3 ms |
| Scroll frames, p99 (median of 5 launches of 90 s) | not a gate | 15.5 ms | 16.1 ms | 13.1 ms |
| Scroll frames, p95 and p99 (one launch of 300 s) | not a gate | 9.4 and 14.7 ms | 10.0 and 15.3 ms | 9.1 and 11.7 ms |
| Idle memory with three tabs, median of 3 runs | not a gate | 107.0 MB | 107.1 MB | 121.7 MB (121.6 to 121.8) |
| Idle processor use, watcher on | not a gate | 0.00 % | 0.00 % | 0.00 % |

**Read before comparing.** The baseline is the commit tagged `v0.6.1`. That is the code of the recorded 0.6.1 run (`a4c79f4f1f`) plus the fixes made after it. It already reads 9.5 % above 0.6.1 on the worst first-rows launch (241 against 220 ms, from the rounded figures; 9.7 % from the recorded values, 240.8 against 219.6 ms). On the same comparison the summary reads scroll-frame p95 7.7 % and p99 3.7 % higher. The load average at the start of the run was 18.7 (2.15 at the end); the script waited 253 s for its conditions. No cause of the difference is claimed.

**The idle rise is in the window buffers.** Window drawables in the runs that read them, at 16,646,144 bytes each:

| Idle reading (3 runs each) | 0.6.1 | Baseline | After the move |
|---|---|---|---|
| Empty window | 2 | 2 | 2 |
| Repository loaded (the memory gate) | 2 | 2 | **3** |
| Three tabs | 2 | 2 | **3** |
| A branch soloed | 2 | 2 | **3** |
| File history and blame open | 3 | 3 in two runs, 2 in one | 3 |

Every idle reading with a repository loaded now holds three drawables (49.9 MB of window buffers). Before the move the idle repository, three-tab and soloed readings held two (33.3 MB). On the gate's run the window buffers grew by one drawable, 16.6 MB. The rest of the footprint fell from 46.8 to 44.1 MB, so the worst idle figure rose by 13.9 MB, from 80.1 to 94.0 MB. The cause of the third drawable is not established.

**The three-tab figure is above 120 MB.** 120 MB is the limit of the idle gate. The gate does not read this run.

**The stop rule (decision 9).** ADR-0132 point 9 reads: "Over 10 % worse on any": first rows, idle memory, or scroll-frame p95 or p99 more than 10 % worse than 0.6.1, and ends: "The third drawable level is read apart and does not trigger this alone."

- As measured, idle memory is 17 % worse than 0.6.1 (worst run).
- Read apart from the window buffers, none of decision 9's figures is more than 10 % worse. First rows are 3.6 % higher on the worst launch (228 against 220 ms; 3.9 % from the recorded values, 228.2 against 219.6 ms). Idle memory without the buffers is lower. Scroll-frame p95 and p99 are lower.
- **The main agent's reading of the clause:** the stop rule did not fire, and the round continues. This is not a decision of the maintainer. The clause was written when the drawable level varied by chance between runs; see question 2 of the outcome below. (Accepted later on 2026-12-30: outcome, questions 1 and 2.)

**Scroll frames are not strictly comparable.** The new GPUI can put off presenting a frame on macOS (`DrawOutcome::Deferred`, when no drawable is ready yet; rule A6 of the `gpui-rules` skill). So the figures of the two GPUI versions may not measure quite the same thing. (On 2027-01-01 the maintainer chose a new series from 0.6.2: outcome, question 11.)

## Pictures (P8)

Compared and retaken on 2026-12-30, on the maintainer's Mac (1512 by 982 points, 2x), with `tools/screenshots/capture.py` and the demo repository. Every picture was made twice that morning: by the rig built from tag `v0.6.1` and by the rig built from this branch (`4fcd30bf` and the rig fix below), so that neither the dates nor the folder hide or add a difference. The two were compared pixel by pixel, and the differences were looked at enlarged. As a control, the pictures of the `v0.6.1` rig were compared with the published ones: `blame-gutter`, `tab-bar`, `welcome` and `graph-lanes-crop` were identical to the pixel, and the others differed only in relative dates and in the box over the path.

**Judged.** Noise, not retaken: text runs that stand one or two device pixels (0.5 to 1 point) further left or right, with the same text, colours and lines. Changes of the look, retaken: the **Parent** (**Parents**) label of the commit details now stands level with the parent hash, 5 device pixels (2.5 points) higher than on the old GPUI, because the new GPUI aligns `items_baseline` rows on the text's baseline and the old one did not; and one cut title in the file history shows one letter more, because its text now measures narrower.

**Animations.** The three animations were compared too. At their size the difference is subtle: the label moves by about 1 to 2.5 pixels. They were retaken at first and then, by the maintainer's decision below, put back as they were published.

**Sizes.** Every still has the same size in pixels as the published one, and the same rounded corners, once the rig gave its window the content size (below).

| Picture | Used in | Changed | What changed | Retaken |
| --- | --- | --- | --- | --- |
| `context-menu` | guide: commit details and diff | yes | the Parent label | yes |
| `details` | guide: commit details and diff | yes | the Parent label | yes |
| `details-no-branch` | guide: hide and solo | yes | the Parent label | yes |
| `diff-split` | guide: commit details and diff; architecture: diff | yes | the Parent label; the diff toolbar's items drift up to 2.5 points | yes |
| `diff-inline` | guide: commit details and diff | yes | as `diff-split` | yes |
| `diff-unified` | no page | yes | as `diff-split`, drift up to 3 points | yes |
| `finder` | README; guide: search and finder | yes | the Parents label, behind the box | yes |
| `left-panel` | guide: tour | yes | the Parents label | yes |
| `one-column-labels` | guide: graph | yes | the Parent label; the diff toolbar as `diff-split` | yes |
| `row-menu` | guide: hide and solo | yes | the Parent label; the menu is a device pixel narrower | yes |
| `row-menu-submenu` | guide: hide and solo | yes | the Parent label; text drifts up to 1.5 points | yes |
| `row-menu-no-branch` | guide: hide and solo | yes | the Parent label | yes |
| `search` | README; guide: search and finder | yes | the Parent label | yes |
| `history-blame` | README; guide and architecture: history and blame; design record 0099 | yes | one cut title in the history list shows one letter more ("mois..." is now "moist...") | yes |
| `open-commit-diff` (GIF, WebP) | README; guide: commit details and diff | subtle | the Parent label | no (maintainer) |
| `panels` (WebP) | guide: panels and layout | subtle | the Parents label | no (maintainer) |
| `scroll` (WebP) | guide: graph | subtle | the Parents label | no (maintainer) |
| `overview` | README; home page; architecture: overview; design record 0010 | noise | text 1 to 2 pixels | no |
| `overview-callouts` | guide: tour | noise | text 1 to 2 pixels | no |
| `graph-lanes` | source of the crop | noise | text 1 pixel | no |
| `graph-lanes-crop` | README; guide: graph | noise | text 1 pixel | no |
| `uncommitted` | guide: graph; design records 0055 and 0071 | noise | text 1 pixel | no |
| `stash-row` | guide: graph | noise | text 1 pixel | no |
| `compare` | README; guide: graph | noise | text 1 to 2 pixels | no |
| `hide-and-solo` | README; guide: hide and solo | noise | text 1 to 2 pixels | no |
| `blame-gutter` | guide: file history and blame | noise | text 1 to 2 pixels | no |
| `command-palette` | guide: search and finder | noise | text 1 pixel | no |
| `panels-collapsed` | guide: panels and layout | noise | text 1 pixel | no |
| `welcome` | guide: tour | noise | text 1 pixel | no |
| `tab-bar` | README; guide: tabs | noise | text 1 to 2 pixels | no |

**What the retaken pictures also carry.** The relative dates are those of 2026-12-30, so a retaken picture can read "3 weeks ago" where a kept one reads "2 weeks ago" or "last week". The black box over the path has another width. No text of the guide quotes either.

**Not looked at.** No Windows picture of the application is published. The four captures in `docs/design/screenshots` (version 0.5.0) are on no page and were not retaken; the mockups under `docs/design` are not captures of the application.

**The rig was broken by the pin move.** The new GPUI takes the bounds asked for as the window's frame, title bar included. The product allows for that (`window_frame`), the screenshot example did not, and its pictures came out 64 pixels short. The fix at first resized the window to the content size once it was open. Since the maintainer's decision below, the example opens its window the way the product does: it makes room for the system's frame (`make_room` in `window_frame`) before the window exists, and resizes nothing. What it asks for with `--size` (`ask_size`: whole-point origin, not resizable) is tested; the configure closure in the example's `main`, which centres the size (`Bounds::centered(..)`) and makes the room (`make_room(options)`), is written without a test under the standing test-first exception (window size and placement). The product itself is as it was: on the same Mac the application built from `v0.6.1` and the one built from this branch both open a window of 1280 by 832 points, which is a content of 1280 by 800 (read from the window's size alone, with a settings folder of its own).

**Decided by the maintainer on 2026-12-30.** Four questions were put to them: the new position of the **Parent** label; the slightly narrower text (runs move by up to 1 point, up to 3 points in the diff toolbar, and a cut title can show one letter more); how the screenshot rig opens its window; and whether the three animations needed retaking. Their words: "1, new parent label accepted for now, until I see it in manual test I assume is not deal breaker. 2. same for slightly narrower text. 3. screenshots open its window the way the product does. 4. no need retaking animations due to subtle changes only".

- The **Parent** label: accepted for now.
- The narrower text: accepted for now.
- The screenshot rig opens its window the way the product does.
- The animations are not retaken.

**Still to come.**

- The maintainer looks at the label and the text in a manual test; both acceptances stand until then. (A manual test was made on 2026-12-31; what it settles is under outcome, question 5.)
- A picture taken with the changed rig has not yet been compared with a published one: the pointer guard of `capture.py` refused every capture tried on 2026-12-30. The comparison: build the rig (`cargo build --release -p gitmedussa --example screenshot-scenes`), make the demo repository (`python3 tools/demo-repo/make-demo-repo.py <work>/aurora-station`), run `capture.py run --binary target/release/examples/screenshot-scenes --repo <work>/aurora-station --out <out> --only details` with the pointer clear of the window, and compare `<out>/details.png` with `docs/assets/screens/details.png`: 2560 by 1664 pixels, and the same pixels above the bottom 52 except the relative dates. The new picture is not committed. (On 2027-01-01 the maintainer chose to have it done with 0.7.0's pictures: outcome, question 6.)

## Round 0.6.2 outcome

Written on 2026-12-30. The round is built and benchmarked and waits for the maintainer's merge; the pull request that ends the round is for the maintainer to merge. **Nothing is merged into `main`, tagged or released**: the maintainer does that, and only on their word. The work ran on the branch `iteration/6.2-gpui-move`, cut from `main` after the merge of pull request 38, and was built on small branches `it62/<name>`. Version 0.6.2 is in the workspace `Cargo.toml`. The tip before this close-out is `d7fec94f`.

**Since then (recorded on 2026-12-31):** the maintainer merged pull request 39 on 2026-12-31 (`main` `99a1b986`) and asked for the release. Tag `v0.6.2` was pushed on that commit, and 0.6.2 was published the same day as a pre-release with a macOS Apple Silicon disk image, Windows x64 and ARM64 installers and `SHA256SUMS`. The report below is as written on 2026-12-30, except where a later date is given.

### What was built

The writer and reviewer of each package are those of the plan, with the efforts as planned. The models were checked against the `Co-Authored-By` lines of the commits; the efforts cannot be read from them.

| Package | What it became | Writer; reviewer |
|---|---|---|
| P1 | The records that open the round: [ADR-0132](../../decisions/adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md) and this page | Sonnet, medium |
| P2 | The baseline benchmark on the old pin | Main agent |
| P3 | GPUI pinned to `zed-industries/gpui` at `8033604e6b36262fd4548998ff5d0091d824ff37` (dated 2026-12-29), with GPUI's default features off, the product's calls and the test context following the new GPUI, and the window opening at its content size, by asking the system for the frame before the window exists (`window_frame`) | Opus, high; Opus, high |
| P3b | A follow-up to P3: the safety net that resizes the window on Windows compares in device pixels | Opus (commits); not planned |
| P4 | The other dependencies and the lock file | Opus, high; Opus, high |
| P5 | The `gpui-rules` and `gpui-test` skills rechecked against the new pin | Opus, high; Opus, high |
| P6 | The benchmark after the move | Main agent (the commits are Sonnet's) |
| P7 | The third drawable probe and a text for GPUI | Sonnet, high; the review commits are Opus's, where the plan said Sonnet |
| P8 | The pictures compared and the changed ones retaken | Sonnet, high; Sonnet, medium |
| P8b | The maintainer's answer 3: the screenshot rig opens its window the way the product does | Sonnet (commits); not planned |
| P9 | This close | Sonnet, medium; Sonnet, medium |

P3b and P8b were not in the plan explained before the go. After the benchmarked commit `4fcd30bf`, the only change to the product's code is that the library exports `make_room` for the screenshot rig; the rest is the rig, its tests, comments and the version number. The benchmark was not run again.

The dependencies as shipped: `md-5` 0.11.0 and `windows-sys` 0.61.2; the lock file went from 634 to 526 packages. The program file, release build:

| System | 0.6.1 (`d60fe50f`) | Round 0.6.2 |
|---|---|---|
| macOS, Apple Silicon (built on the maintainer's Mac) | 8,882,768 bytes | 6,667,024 bytes (`d7fec94f`) |
| Windows x64 (CI) | 12,399,104 bytes | 8,370,176 bytes (`4fcd30bf`) |
| Windows ARM64 (CI) | 10,685,440 bytes | 7,132,160 bytes (`4fcd30bf`) |

### Benchmark after the move

The figures are in "Benchmark before and after the move" above. In short:

- All three gates passed: first rows worst 228 ms, idle memory worst 94.0 MB, growth -4.1 %.
- **Idle memory is 17 % higher than in 0.6.1** as measured (94.0 against 80.1 MB, worst runs). Read apart from the window buffers it is lower (44.1 against 46.8 MB).
- The stop rule of decision 9 was read by the main agent as not having fired. The maintainer accepted that reading for this round on 2026-12-30, after the pull request was opened ("1. is fine.", question 1 below); that does not change decision 9 or decide that the drawable is never limited.

### The third window drawable

Probed on 2026-12-30 with no patch: [research note, "Probe of 2026-12-30"](../../research/gpui-third-drawable.md). With a repository loaded, an idle window held three drawables in all 25 launches first read at 2 s or later, and in 3 of 5 read from 0.3 s. No window went back from three to two. GPUI's new prefetch of a drawable is a possible cause, not a shown one. Whether two drawables would be enough cannot be measured without a change.

The text for a discussion in zed-industries/gpui is at the end of the note. It is ready for the maintainer to post. Claude posted nothing. No post is recorded at the time of this report. (On 2027-01-01 it was still not posted and stays owed: question 3 below.)

### Code written under the standing test-first exception

Only code the test platform cannot observe (approved 2026-12-04: pixel painting, window size and placement, the program entry point, quit behaviour).

1. The macOS `system_surround` in `crates/gitmedussa/src/window_frame.rs`, which asks AppKit for the title bar's height (a window can only be made on the process's main thread, where no test runs). The Windows one has a test with a real window, run by CI.
2. The wiring of `make_room` in `launch` (`crates/gitmedussa/src/lib.rs`).
3. `keep_content_size` in the same file: the one-time resize on Windows when the content came out at another size.
4. The program entry: `main.rs` did not change. What is new on the entry path is items 2 and 3.
5. The screenshot rig's configure closure in the example's `main`: `Bounds::centered(..)` and `make_room(options)`. The rig's earlier resize after the open is removed.

### Where the method was not kept

- Three merge commits have no `Co-Authored-By` line: `37564a59`, `89af7747` and `1963e456`.
- Test-first was reported as not kept for `add_title_bar`, a helper of the window frame since replaced by `make_room`. The history cannot show the order: its first commit (`15adc9d5`) holds the function and its tests together.

### Seen on the real window

- The benchmark ran on the real window, and the pictures were compared on it: the **Parent** label stands 2.5 points higher, and text runs up to 1 point narrower (up to 3 in the diff toolbar).
- The product built from `v0.6.1` and from this branch both open a window of 1280 by 832 points (a content of 1280 by 800).
- The maintainer has not tried this build by hand. (So on 2026-12-30. A manual test of 0.6.2 passed on 2026-12-31: question 5 below. Recorded on 2027-01-01: the build tested showed "Version 0.6.2 (baa0ca9)" in About. `git diff --name-only baa0ca9 v0.6.2 -- . ':!docs'` lists no files, so the product code tested equals the released code. It was not the released installer.)
- Windows was checked by CI only and was not seen on a screen.

### Not done

- Nothing is done about the third drawable: no patch and no product change.
- The upstream discussion is not posted by Claude.
- A picture taken with the changed screenshot rig is not yet compared with a published one ("Still to come" above). (On 2027-01-01 it was placed with 0.7.0's pictures: question 6 below.)
- Nothing new from GPUI is adopted.
- No release. (So on 2026-12-30. 0.6.2 was released on 2026-12-31.)

### Assumptions and open questions for the maintainer

**Questions 1, 2, 4, 7, 8 and 19 were answered on 2026-12-30, after the pull request was opened. Question 9 was answered on 2026-12-31, and question 5 is settled by the main agent's reading of the maintainer's manual test of that day. Question 22 is settled by a correction of 2027-01-01. Questions 3, 6, 10 to 18, 20 and 21 were answered on 2027-01-01. No question of the list waits for an answer. Two answered questions leave something owed: the upstream post (3) and the screenshot comparison (6).** The numbers inside the quoted answers are those of the list put to the maintainer in conversation, not of this list.

The answers of 2027-01-01 followed the maintainer's words "Better ask me the 14 questions before we go with 0.7.0". They were given in the question dialog. The recommended option was listed first in each question and marked; the chosen labels, which were not always the recommended one, are quoted here without that mark. The questions are quoted as they were put, without their opening "Round 0.6.2, question N:". What follows from an answer is the text of the chosen option in the main agent's words, not the maintainer's.

1. **Third drawable: answered on 2026-12-30.** Put to the maintainer as: "Third drawable: keep it at about 94 MB idle, or try to limit it in the product. You said to continue and look at it again, so I continued on my reading of your stop rule; that reading is yours to confirm." Their answer: "1. is fine." This accepts the third drawable as it is for this round, and the main agent's reading that the stop rule did not fire. It is not a decision never to limit the drawable: their words "we need to relook at the extra window buffer" and the upstream discussion, which they post themselves, still stand.
2. **The stop rule: answered on 2026-12-30**, by the same answer, "1. is fine.", to the question quoted under 1. The main agent's reading that the stop rule did not fire is accepted for this round. The clause "The third drawable level is read apart and does not trigger this alone" (ADR-0132, point 9) is not reworded.
3. **The upstream discussion: answered on 2027-01-01; the post is still owed.** Put to the maintainer as: "the discussion about the extra window buffer (third drawable) in zed-industries/gpui, which you chose to post yourself. The text is in docs/research/gpui-third-drawable.md. Where does it stand?" Their answer: "Not posted, stays owed". The maintainer still intends to post it. It has no date and does not block 0.7.0.
4. **Idle memory with three tabs: answered on 2026-12-30.** Put to the maintainer as: "Three tabs idle: 121.7 MB against about 107 MB. It is not gated, but it is above the gate's 120 MB figure." Their answer: "2. it is fine."
5. **The Parent label and the narrower text: settled on 2026-12-31.** They were accepted for now on 2026-12-30, with the maintainer's manual test owed before a release. On 2026-12-31, after 0.6.2 was released, the maintainer reported on the manual test: "Manual tests passed, I didn't notice anything out of ordinary." The words name neither the label nor the text. That both points are thereby settled is the main agent's reading.
6. **The screenshot rig: answered on 2027-01-01; the comparison is still owed, in 0.7.0.** Put to the maintainer as: "the screenshot rig was changed to open its window the way the product does, but no real picture was compared after the change (the pointer guard refused while you used the Mac). It needs the screen for about 20 minutes with the pointer parked. When?" Their answer: "With 0.7.0's pictures". The comparison is made in the screen session in which 0.7.0 retakes guide pictures, and a fault of the rig found then is fixed in 0.7.0. The commands are under "Still to come".
7. **`md-5`: answered on 2026-12-30; closed.** Put to the maintainer as: "`md-5` 0.11.0: it is both GPUI's version and the latest; confirm it or go back to 0.10.6." Their answer: "5. I don't understand why this is even a question. What am I missing ? it meets the criteria we set at the start, right?" It does: "upgrade all" and "match GPUI" both give 0.11.0, so `md-5` 0.11.0 stands. The question arose because the main agent's brief was narrower than the maintainer's decision, not from any doubt about the result.
8. **`windows-sys`: answered on 2026-12-30; closed.** Their words: "windows-sys again not sure why this is a question, we agreed to keep gpui dependencies as they are, and only challenging up those that are not from gpui." So it stays at 0.61.2, the version GPUI uses. The question arose because the main agent listed it, not from any doubt. For information: a second `windows-sys`, 0.101.0, is in the Windows test build only.
9. **Shaders: answered on 2026-12-31; closed.** The question was: `runtime_shaders` is kept, as in 0.6.1; GPUI can now take prebuilt Metal shaders through `GPUI_SHADERS_DIR`; keep, or change? After a [comparison of both builds](../../benchmarks/shaders-comparison.md), and asked "Keep runtime shaders and close the open point, or measure the cold start first?", the maintainer answered: "1. keep runtime shaders and close open point. I don't see it worth." So `runtime_shaders` stays and the cold start is not measured.
10. **Baseline noise: answered on 2027-01-01.** Put to the maintainer as: "the baseline run on unchanged 0.6.1 code already read 9.7 % above the recorded 0.6.1 worst first-rows figure, so a '10 % worse than the recorded figure' rule sits inside the noise. How should later rounds read a benchmark against the previous version?" Their answer: "Same-day baseline, medians". In later rounds, a round that could change performance runs a baseline of the previous version on the same day and compares medians. The gates do not change ([how an iteration runs](../iteration-process.md#speed-gates-and-the-benchmark)).
11. **Scroll frames: answered on 2027-01-01.** Put to the maintainer as: "scroll frame figures of 0.6.2 are not strictly comparable with 0.6.1 and earlier, because the new GPUI can defer a frame on macOS (longest frame 41.6 ms against 37.6 ms in 0.6.1). How should the records treat this?" (38.3 ms in the baseline.) Their answer: "New series from 0.6.2". The difference is accepted. The results pages say that the scroll-frame series starts again at 0.6.2 and that earlier figures are not comparable. No product or tool work.
12. **Windows, never seen on a screen this round: answered on 2027-01-01.** Put to the maintainer as: "on Windows, nobody has seen this round's window on a screen (border at 125/150/175 % scaling, Windows 10, taskbar at top or left, small displays). The code has a one-time safety-net resize (keep_content_size) in case the first size is wrong. Keep or remove it?" Their answer: "Keep until seen on Windows". The resize stays until someone has looked at 0.6.2 or a later version on a real Windows screen. The unseen cases are listed as [known limits](../../guide/limits.md#systems-and-installers).
13. **The benchmark's `window_problem` check: answered on 2027-01-01.** Put to the maintainer as: "the benchmark's window_problem check compares window sizes in points, while on Windows the product compares in device pixels. The benchmark only runs on your Mac today. Change the check?" Their answer: "When Windows benchmarking is planned". It is left as it is. It is the thing to fix first if a benchmark is ever run on Windows.
14. **The `gpui-test` skill's licence: answered on 2027-01-01; closed.** Put to the maintainer as: "the project skill .claude/skills/gpui-test was ported from Zed's repository, and its NOTICE treats it as Apache-2.0 from the gpui repository's statements. It ships in this public repository. Is that reading acceptable to you?" Their answer: "Accept as it is". [The notice](https://github.com/davidbejar/gitmedussa/blob/main/.claude/skills/gpui-test/NOTICE.md) stays as written. The words "ported from Zed's repository" are the question's: the notice says that the file is now an unmodified copy from zed-industries/gpui at the pinned commit, a repository that had ported it from Zed. The option said that this is the main agent's reading of the repository's statements, not legal advice.
15. **Fresh releases in the shipped set: answered on 2027-01-01.** Put to the maintainer as: "three dependencies in the shipped programs were very fresh releases when taken (flate2 1.2.0, bitflags 2.13.3, thiserror 2.0.27). Their diffs were read and judged harmless. Accept, and is a rule wanted for the future?" Their answer: "Accept, read diffs as now". The three stand. In future rounds a fresh release is taken only after a subagent has read its diff and the review confirms it.
16. **`unicode-properties` and the Unicode-3.0 licence: answered on 2027-01-01.** Put to the maintainer as: "the crate unicode-properties now also carries the Unicode-3.0 licence (beside MIT/Apache-2.0). It is in the build but not in the shipped programs. Accept?" Their answer: "Accept, list it in notices". The licence is accepted, and it is named if a third-party notices file is made. Because the crate is not in the shipped programs, how that file treats it is to be settled when the file is designed, in 0.7.0. (Note of 2027-01-02: the words "in the build" are the question's and are not right. The crate is listed in `Cargo.lock` only, and is in no build of the three shipped targets.)
17. **Licences and advisories: answered on 2027-01-01; work for 0.7.0.** Put to the maintainer as: "the installers hold no third-party notices file (licences of the crates compiled in), and CI runs no advisory or licence check such as cargo deny. Do you want these, and when?" Their answer: "Both, in 0.7.0". A package in 0.7.0 generates a third-party notices file into the installers and adds a `cargo deny` job (advisories and licences) to CI.
18. **The generated benchmark tables: answered on 2027-01-01; work for 0.7.0.** Put to the maintainer as: "the generated benchmark tables show a bare PASS for 0.6.2's idle memory, and the idle chart's caption does not explain the rise from about 80 to 94 MB (the third drawable). Change the generator?" Their answer: "Add a note to chart and table". It is a small tools change, test first: the generator can carry a note for a version, and 0.6.2's idle figure gets one that names the third drawable. Asked "You chose a note in the generated benchmark chart and table for 0.6.2's idle memory (a small tools change, test first). When should it be built?", the maintainer chose "In 0.7.0".
19. **Edition: answered on 2026-12-30.** This workspace is on Rust edition 2021, GPUI on 2024. Their words: "Rust edition 2024 for 0.7.0." The move to edition 2024 is decided for version 0.7.0 and is not part of this round.
20. **A possibly flaky test: answered on 2027-01-01.** Put to the maintainer as: "the test at crates/gitmedussa/tests/diff_real.rs line 79 (a 20-second wait on a real Git diff) timed out once on the macOS CI and passed on rerun. What should be done?" Their answer: "Watch only". No work now. If it fails again, that is recorded and then looked into.
21. **The interface tests' window context: answered on 2027-01-01.** Put to the maintainer as: "the interface tests' window context (crates/gitmedussa/tests/common/visual.rs) leaks its window on purpose, to avoid unsafe code, and reads GPUI's diagnostic App::debug_state(), whose layout may change with a later GPUI pin. It is test code only. Acceptable?" Their answer: "Accept, recheck at each pin move". (The question says the window context "leaks its window"; what the code leaks is the context, and the application drops its windows when a test ends: the comment on `into_mut` in that file.) It stays, and the file is rechecked whenever the GPUI pin moves (rule X9 of the `gpui-rules` skill).
22. **Older pages still say "not released" or "waits for the merge": settled by a correction of 2027-01-01.** They did so for rounds that are released (iteration 5, fix round 0.5.1, iteration 6, fix round 0.6.1 and their records). The question was: correct them, or keep them as reports of their day? The maintainer's instruction: "Yes, 3 and 4 should be fixed, before we do 0.7.0", where 3 was this point in the list put to them in conversation. The pages were corrected on 2027-01-01: lines that state the present were changed, and the reports keep their text and carry dated notes.

**A further question, not part of the list: the download size in the README, answered on 2027-01-01; closed.** Put to the maintainer as: "Found while correcting the README: it says "About a 3 MB download", and the 0.6.2 macOS dmg is 2,346,627 bytes (about 2.3 MB). Correct it?" Their answer: "Leave "about 3 MB"". The README sentence is not changed.
