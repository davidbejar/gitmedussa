# Memory

This page explains what the official benchmark measured for gitMedussa 0.5.1's memory, what is
known about where it goes, and how memory is kept following the screen rather than the repository.
Every result over time is in the [Performance](../performance/overview.md) part.

## How memory is measured

The project measures the **physical footprint**, as macOS's `/usr/bin/footprint` reports it: the
memory that counts against the process, including GPU surfaces the window owns. It is not the
resident size that `ps` shows; that is recorded too, but not gated. Unless a figure names
another version, all figures here are from the official 0.5.1 benchmark run on the reference
machine, with the 100,000-commit synthetic repository, in megabytes of 1,000,000 bytes. There are no Windows figures.

Two words matter for reading the figures. A **drawable** is one of the GPU surfaces a macOS window
draws into and shows; a GPUI window holds two or three. Their memory is of the kind macOS calls
**IOSurface**, so the benchmark reads it under that name. One drawable at the benchmark's 1280 by
800 window on a 2x display is 16,646,144 bytes: the window's pixels times 4, plus 262,144.

## The 0.5.1 figures

| Scenario | Footprint (median) | IOSurface (drawables) | Drawables | Runs |
|---|---|---|---|---|
| Empty window, no repository | 61.3 MB | 33.3 MB | 2 | 3 |
| The 100,000-commit repository open, idle (**gate**: under 120 MB) | 78.4 MB (max 79.2) | 33.3 MB | 2 | 3 |
| During five minutes of continuous scrolling, start to end (**gate**: growth under 10 %; one run) | 107.0 to 107.8 MB (0.8 %) | | | 1 |
| The file history screen open, File view shown, blame complete | 100.5 MB | 49.9 MB | 3 | 3 |
| Three 100,000-commit repositories open as tabs, idle (recorded, not gated: the 120 MB idle limit is for one repository and does not apply here) | 120.5 MB | 49.9 MB | 3 | 3 |
| The diff dataset before any diff is opened | 80.2 MB | | | 1 |
| The same after opening and closing a 200,000-line diff, five cycles | 136.0 to 144.9 MB | | | 1 |

Read these with four cautions:

- **The window's own buffers are a large share, and it has changed since.** On the GPUI of 0.5.1 a
  launch sometimes ended up with three drawables, and any scrolling took it to three, where it stayed.
  So two runs could differ by one drawable with no change in the program. The idle-repository runs
  above were all at two; earlier official runs measured the same case at about 95 MB with a third, and
  the scroll run's 107 MB is at that higher level.
  With the GPUI of round 0.6.2, a window with a repository open **usually holds three drawables,
  without any scrolling**: in all 12 idle readings of that round's benchmark with a repository loaded.
  An empty window usually holds two. Idle with the 100,000-commit repository then reads 93.9 MB
  (max 94.0), against 79.8 MB (max 80.1) in 0.6.1: one more drawable (16.6 MB), and about 2.7 MB less
  of everything else (worst runs compared). No window was seen to go back to two by itself.
  GPUI allows three (`setMaximumDrawableCount(3)`) and nothing in it gives the third's memory back;
  which change made it usual is not established. See the
  [research note on the third drawable](../research/gpui-third-drawable.md) and
  [Round 0.6.2](../project/iterations/round-0-6-2.md). The question was raised upstream as Zed
  discussion 68093.
- **The three-tab case is a worst case**: three distinct, fully loaded 100,000-commit histories,
  not what three ordinary repositories cost.
- **The scroll gate rests on one run.** The benchmark makes one five-minute scroll per official
  run.
- **The figures are not a breakdown.** The scenarios differ in more than one thing (drawables, what
  is loaded, what the allocator kept), so subtracting one from another does not give the cost of a
  component.

How the third drawable is handled, and that nothing is built for it yet, is in [ADR-0099](../decisions/adr/0099-postpone-the-third-window-drawable.md) (status: open; measured in round 0.6.2, and whether to limit it is for the maintainer).

## What is known about where it goes

Very little has been broken down by measurement. What is known:

- An empty window, with no repository, is 61.3 MB. Of that, 33.3 MB is the two drawables.
- The other 28 MB of the empty window is not broken down by any measurement so far.
- With the 100,000-commit repository open and idle, the footprint is 78.4 MB, at the same two
  drawables. The commit store alone was measured separately at about 11 MB (below), but no
  measurement splits the rest of the difference.

## Component sizes, measured separately

These come from separate measurements recorded in the code's documentation and the crate guide,
not from the official benchmark, and on other dates:

| Component | Size | Source |
|---|---|---|
| Commit store, 100,000 commits | 10.99 MB, 110 bytes a commit, in 26 batches (the module documentation estimates about 100) | crate guide (undated) |
| Lane layout, 100,000 commits (steady test history) | 701 KiB persistent: 288 KiB of encoded rows plus checkpoints | `layout/mod.rs`, 2026-12-04 |
| Lane layout, the project's benchmark repository | 310 KiB | `layout/mod.rs` |
| File history list | about 158 bytes a row (15.8 MB for 100,000 rows) | the design records of the file history screen |
| Blame model | about 47 bytes a line, on the 13,462-line file of the tests | `blame/mod.rs` |
| Two extra `cat-file` processes while a diff is open | about 11.5 MiB resident, in those processes | `details/mod.rs` |
| Left panel icon shapes | at most 256 cached shapes, about 600 KB at worst | `shell/left_panel/icons.rs` |

## Why it stays small

The design rule is that memory follows **what is on screen**, not the size of the repository. The
history itself has to be held (it is what the graph shows), so it is held compactly. Everything
derived from it is computed for the visible rows only.

**The history, compactly.** A commit is about 110 bytes in flat arrays: a 20-byte id, a 24-byte
record, its parent ids and its subject in a shared text buffer, with authors numbered once per
load. Nothing is a `String` or a `Vec` per commit, and there is no map from every commit to its
row. The lane layout keeps a few bytes a row plus a checkpoint every 256 rows. See
[Loading the history](loading-history.md) and [Graph layout](graph-layout.md).

**Only visible rows are built.** The graph fills a reusable `RowWindow` for the rows in view and
caches the text of at most 512 rows. The Diff view and the File view lay out and shape only the
rows in view.

### Bounded caches

Every cache the product keeps has a limit:

| Cache | Bound |
|---|---|
| Commit details answers (commit object and changed-file list), per details worker | 8 answers and 2 MiB together; an answer over half of that, 1 MiB, is not kept |
| Graph row texts | 512 rows (`CACHE_ROWS` in `graph/rowtext.rs`) |
| Diff view caches (shape, blocks, words, inline) | twice the entries the last frame used, plus 64, each |
| Left panel icon shapes | two generations of 128 shapes |
| Ahead and behind counts | 4,096 pairs |

There is no cache of file contents or diffs: a diff's texts are held only while it is shown.

**Bounded streams.** Git's output is read in blocks (256 KiB for the history, 64 KiB for the file
log and blame), and stderr is kept to 16 KiB. The history, file log and blame parsers cap their
fields, and a refresh's comparison load holds only one batch of 512 commits at a time. The watcher
has no event queue at all. [Threads and tasks](threads-and-tasks.md) says where each bound sits, and
[How Git is run](git-process.md#streaming-and-parsing) lists the short outputs read whole with no
limit.

**Processes only while needed.** The object readers' `cat-file` processes start on first use. The
file reader's pair closes as soon as the diff closes, and the file history screen's processes end
with the screen.

**Large diff texts freed off the main thread.** Freeing a diff text of 1 MiB or more runs on GPUI's
background executor, so the main thread does not stall on it. Other memory is freed where it was
last used, often on the main thread.

**Tested, not only intended.** Two allocation tests fail a change that allocates more than its
bound:

- [`tests/layout_alloc.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/layout_alloc.rs)
  fails if pushing 20,000 commits makes 100 or more allocations (3 were measured) or if a warm
  window fill makes any.
- [`crates/gitmedussa/tests/graph_alloc.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/tests/graph_alloc.rs)
  caps one redraw of the whole window with 500 commits loaded: 2,464 allocations in the wide layout
  and 1,789 in the compact one with the left panel open, 2,235 and 1,560 with it collapsed.
  Twenty pointer moves over a column edge, which must not redraw the graph, must cost at most 120
  allocations in all (6 a move). Most of a redraw's allocations are GPUI's own work for the 30 or so rows in view.

## Known issue: memory kept after a large diff

After a very large diff is closed, the footprint stays near the level it had while the diff was
open. In the 0.5.1 run it was 80.2 MB before any diff, 136.0 MB after the first 200,000-line diff
was opened and closed, and 140.9 to 144.9 MB over the next four cycles. The heap is freed, but on
this macOS the allocator does not give freed, grown buffers back to the system. Only an arena, or
mapping buffers of 64 KiB and more directly, would return it at once; neither is built.

The maintainer accepted this as a known issue on 2026-12-09. Windows was not measured; the expectation that the Windows heap returns large blocks sooner is an assumption written down at the maintainer's request, not a measurement. See [ADR-0093](../decisions/adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md) (accepted, with parts that are working choices).

## Limits and open questions

- **Where the empty window's memory goes.** 61.3 MB, of which 33.3 MB is the two drawables. The
  rest, about 28 MB, has not been broken down by any measurement. This is the largest unexplained
  block in the idle figure.
- **The third drawable.** Whether a window holds two or three drawables changes the footprint by
  about 16.6 MB, and the program does not control it.
- **Memory after a large diff** stays high on macOS, as above.
- **One machine, synthetic data.** Every figure is from the reference machine and the synthetic
  repository; there are no Windows figures.
