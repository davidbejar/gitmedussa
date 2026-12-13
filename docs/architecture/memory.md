# Memory

This page explains where gitMedussa's memory goes, what the official benchmark measured for 0.5.1, and the techniques that keep memory proportional to what is on screen rather than to the size of the repository. It is for an engineer who wants to understand a memory figure or keep one low. How the figures are measured, and every result over time, is in the [Performance](../performance/overview.md) section.

## How memory is measured

The project measures the **physical footprint**, as macOS's `/usr/bin/footprint` reports it: the memory that counts against the process, including GPU surfaces the window owns. It is not the resident size that `ps` shows; that is recorded too, but not gated. All figures here are from the official 0.5.1 benchmark run on the maintainer's M1 Pro (16 GB, macOS 27.2.1), with the 100,000-commit synthetic repository, in megabytes of 1,000,000 bytes. There are no Windows figures.

## The 0.5.1 figures

| Scenario | Footprint (median) | Window buffers (IOSurface) | Drawables | Runs |
|---|---|---|---|---|
| Empty window, no repository | 61.3 MB | 33.3 MB | 2 | 3 |
| The 100,000-commit repository open, idle (**the gate**, under 120 MB) | 78.4 MB (max 79.2) | 33.3 MB | 2 | 3 |
| During five minutes of continuous scrolling, start to end (**the gate**, growth under 10 %) | 107.0 to 107.8 MB (0.8 %) | | | 1 |
| The file history screen open, File view shown, blame complete | 100.5 MB | 49.9 MB | 3 | 3 |
| Three 100,000-commit repositories open as tabs, idle (recorded, not gated: the 120 MB idle limit is for one repository and does not apply here) | 120.5 MB | 49.9 MB | 3 | 3 |
| The diff dataset before any diff is opened | 80.2 MB | | | 1 |
| The same after opening and closing a 200,000-line diff, five cycles | 136.0 to 144.9 MB | | | 1 |

Read these with three cautions:

- **The window's own buffers are a large, variable share.** On macOS, a GPUI window holds two or three *drawables* (the GPU surfaces it draws into). One drawable at the benchmark's 1280 by 800 window on a 2x display is 16,646,144 bytes (the window's pixels times 4, plus 262,144). A launch sometimes ends up with three and any scrolling takes it to three, where it stays; so two runs can differ by one drawable with no change in the program. The idle-repository runs above were all at two drawables. Earlier official runs measured the same idle case at about 95 MB when the window held a third, and the scroll run's 107 MB is at that higher level. The cause is in GPUI (it sets `setMaximumDrawableCount(3)`), as the [research note on the third drawable](../research/gpui-third-drawable.md) explains, and the question was raised upstream as Zed discussion 68093.
- **The three-tab case is a worst case**: three distinct, fully loaded 100,000-commit histories, not what three ordinary repositories cost.
- **The figures are not a breakdown.** The scenarios differ in more than one thing (drawables, what is loaded, what the allocator kept), so subtracting one from another does not give the cost of a component.

<!-- decision: Decisions of 2026-12-10 (fix round after iteration 3): the third window drawable -->
How the third drawable is handled, and that nothing is built for it yet, is in the [decision records](../decisions/index.md).

## Component sizes, measured separately

These come from separate measurements recorded in the code's documentation, not from the official benchmark, and on other dates:

| Component | Size | Source |
|---|---|---|
| Commit store, 100,000 commits | 10.99 MB, about 110 bytes a commit, in 26 batches | crate guide (undated) |
| Lane layout, 100,000 commits (steady test history) | 701 KB persistent: 288 KB of encoded rows plus checkpoints | `layout/mod.rs`, 2026-12-04 |
| Lane layout, the project's benchmark repository | 310 KB | `layout/mod.rs` |
| File history list | about 158 bytes a row (15.8 MB for 100,000 rows) | decision records, iteration 5 |
| Blame model | about 47 bytes a line | `blame/mod.rs` |
| Two extra `cat-file` processes while a diff is open | about 11.5 MiB resident, in those processes | `details/mod.rs` |
| Left panel icon shapes | at most 256 cached shapes, about 600 KB at worst | `shell/left_panel/icons.rs` |

## Why it stays small

The design rule is that memory follows **what is on screen**, not the size of the repository. The history itself has to be held (it is what the graph shows), so it is held compactly; everything derived from it is computed for the visible rows only.

**The history, compactly.** A commit is about 100 bytes in flat arrays: a 20-byte id, a 24-byte record, its parent ids and its subject in a shared text buffer, with authors numbered once per load. Nothing is a `String` or a `Vec` per commit, and there is no map from every commit to its row. The lane layout keeps 2.6 to 3 bytes a row plus a checkpoint every 256 rows. See [Loading the history](loading-history.md) and [Graph layout](graph-layout.md).

**Only visible rows are built.** The graph fills a reusable `RowWindow` for the rows in view and caches the text of at most 512 rows (`CACHE_ROWS` in `graph/rowtext.rs`). The Diff view and the File view lay out and shape only the rows in view; the Diff view's four caches keep at most twice what the last frame used, plus 64.

**Bounded caches.** Every cache the product keeps has a limit:

| Cache | Bound |
|---|---|
| Commit details answers (commit object and changed-file list) | 8 answers and 2 MiB together; an answer over 1 MiB is not kept |
| Graph row texts | 512 rows |
| Diff view caches (shape, blocks, words, inline) | twice the entries the last frame used, plus 64, each |
| Left panel icon shapes | two generations of 128 shapes |
| Ahead and behind counts | 4,096 pairs |

There is no cache of file contents or diffs: a diff's texts are held only while it is shown.

**Bounded streams.** Git's output is read in blocks (256 KiB for the history, 64 KiB for the file log and blame), stderr is kept to 16 KiB, the history, file log and blame parsers cap their fields, and a refresh's comparison load holds only one batch of 512 commits at a time. The watcher has no event queue at all. See [Threads and tasks](threads-and-tasks.md) for where each bound sits, and [How Git is run](git-process.md) for the short outputs that are read whole with no limit.

**Processes only while needed.** The object readers' `cat-file` processes start on first use; the file reader's pair is closed as soon as the diff closes; the file history screen's processes end with the screen.

**Memory returned off the main thread.** Freeing a large diff text (1 MiB or more) runs on GPUI's background executor, so the main thread does not stall on freeing a large diff text. Other memory is freed where it was last used, often on the main thread.

**Tested, not only intended.** Allocation tests fail a change that allocates more than a set bound: [`tests/layout_alloc.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/layout_alloc.rs) (fewer than 100 allocations for 20,000 pushes, of which 3 were measured, and none for a warm window) and [`crates/gitmedussa/tests/graph_alloc.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/tests/graph_alloc.rs), which caps the allocations of one redraw of the whole window with 500 commits loaded (2,464 in the wide layout and 1,789 in the compact one with the left panel open; 2,235 and 1,560 with it collapsed), and requires a pointer move over a column edge, which must not redraw the graph, to cost fewer than 6. Most of what is left is GPUI's own work for the 30 or so rows in view.

## Known issue: memory kept after a large diff

After a very large diff is closed, the footprint stays near the level it had while the diff was open: in the 0.5.1 run, 80.2 MB before any diff, 136.0 MB after the first 200,000-line diff was opened and closed, and 140.9 to 144.9 MB over the next four cycles. The heap is freed, but on this macOS the allocator does not give freed, grown buffers back to the system. Only an arena, or mapping buffers of 64 KiB and more directly, would return it at once; neither is built.

<!-- decision: Decisions of 2026-12-09 (iteration 3, close-out) -->
The maintainer accepted this as a known issue on 2026-12-09. Windows was not measured; the expectation that the Windows heap returns large blocks sooner is an assumption written down at the maintainer's request, not a measurement. See the [decision records](../decisions/index.md).

## Scrolling does not grow memory

The memory growth gate scrolls the 100,000-commit graph continuously for five minutes and compares the footprint at the start and the end: 107.0 MB to 107.8 MB, 0.8 %, in the one official run. The same run recorded 35,849 frames with a median of 8.3 ms and a 99th percentile of 10.8 ms on the 120 Hz display. The frames are covered on the [Performance](../performance/results.md) pages.
