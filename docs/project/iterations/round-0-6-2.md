# Round 0.6.2

Round 0.6.2 is the second round on iteration 6. It was decided on 2026-12-29 and the maintainer gave the go that day. It moves the product from its GPUI pin to a pinned commit of the new GPUI repository and upgrades the other dependencies. This page holds its scope, its packages and, at the close, its outcome report.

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
- **After the move (P6):** commit `4fcd30bf98`, started 2026-12-30 at 05:21 UTC, on mains power, attempt 1. Summary: [iteration-6.2/attempt-1-20261230T052105Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md). The version is not set to 0.6.2 yet, so the run's files say 0.6.1; the performance tables name it 0.6.2 after the round.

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
- **The main agent's reading of the clause:** the stop rule did not fire, and the round continues. This is not a decision of the maintainer. The clause was written when the drawable level varied by chance between runs; see the open question below.

**Scroll frames are not strictly comparable.** The new GPUI can put off presenting a frame on macOS (`DrawOutcome::Deferred`, when no drawable is ready yet; rule A6 of the `gpui-rules` skill). So the figures of the two GPUI versions may not measure quite the same thing.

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

- The maintainer looks at the label and the text in a manual test; both acceptances stand until then.
- A picture taken with the changed rig has not yet been compared with a published one: the pointer guard of `capture.py` refused every capture tried on 2026-12-30. The comparison: build the rig (`cargo build --release -p gitmedussa --example screenshot-scenes`), make the demo repository (`python3 tools/demo-repo/make-demo-repo.py <work>/aurora-station`), run `capture.py run --binary target/release/examples/screenshot-scenes --repo <work>/aurora-station --out <out> --only details` with the pointer clear of the window, and compare `<out>/details.png` with `docs/assets/screens/details.png`: 2560 by 1664 pixels, and the same pixels above the bottom 52 except the relative dates. The new picture is not committed.

## Open questions

- Which commit of zed-industries/gpui is pinned: chosen in P3.
- Decision 9 compares with the 0.6.1 figures, and the baseline on the old pin already stands at 9.5 % above them (9.7 % unrounded) on the worst first-rows launch. How a result after the move is read in that light is for the maintainer.
- After the move a third drawable is held on every idle reading with a repository loaded. Does "The third drawable level is read apart and does not trigger this alone" also cover this, where it was held in 12 of 12 readings with a repository loaded? As measured, idle memory is 17 % above 0.6.1. Open: for the maintainer.

## Round 0.6.2 outcome

To be filled at the close.

### What was built

To be filled at the close.

### Benchmark after the move

To be filled at the close.

### The third window drawable

To be filled at the close.

### Code written under the standing test-first exception

To be filled at the close.

### Where the method was not kept

To be filled at the close.

### Seen on the real window

To be filled at the close.

### Not done

To be filled at the close.

### Assumptions and open questions for the maintainer

To be filled at the close.
