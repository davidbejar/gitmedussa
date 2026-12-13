# Graph layout

This page explains how gitMedussa decides which lane (column) each commit and each line of the
commit graph sits in, how that result is stored in a few bytes a row, and how the graph view turns
a screenful of rows into pixels. It is for an engineer who wants to change the layout or the
painting, or who wants to know why the graph looks the way it does.

## The problem

The graph shows every commit as one row, newest first, in the order `git log --date-order` prints
them: children always above their parents. Each commit is joined to each of its parents by a
*line*. A *lane* is a vertical track a line runs in. A layout must decide, for every row, the lane
of the commit's node and the lane of every line that crosses or touches the row, so that branches
are easy to follow and the graph stays narrow.

Three constraints shape the solution:

- **Rows arrive while the history is still loading**, 64 first and then in batches of 4,096 (see
  [Loading the history](loading-history.md)). The layout must place each row when it arrives and
  never revisit it.
- **The history can be 100,000 commits with hundreds of branches alive at once.** Storing every
  row's lines would take megabytes; drawing must cost only the rows on screen.
- **Painting happens every frame while scrolling**, so producing a window of 60 rows must take
  microseconds.

The answer is `LaneLayout` ([`crates/gitmedussa-core/src/layout/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/layout)):
an incremental layout with fixed rules, a compact encoded history of lane changes, and
*checkpoints*, small copies of the layout's state every 256 rows. To fill any window of rows, the
layout restores the checkpoint before it and replays at most 255 rows.

```mermaid
flowchart LR
    push["push_commit(id, parents)"]
    rules["lane rules, on the open lines"]
    stream["encoded rows: a few bytes each"]
    cp["checkpoint every 256 rows"]
    fill["fill_window(range)"]
    win["RowWindow: GraphRow and Edge values"]
    paint["graph view: quads and paths"]
    push --> rules --> stream
    rules --> cp
    fill -- "restore the checkpoint, replay" --> stream
    cp --> fill
    fill --> win --> paint
```

## The lane rules

A *line* is the link from a commit down to one of its parents; while it is open it waits in one
lane for that parent. Commits arrive children first and each row is final when it is pushed, so
every rule looks only at the rows above. These are the seven rules of
[`layout/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/layout/mod.rs),
in plain words:

1. **A commit's node goes where its lines wait.** All lines waiting for the commit end at its node.
   The node takes the lane of a line that came from a child's *first* parent (its own branch), the
   leftmost of those. Only when every waiting line is a merge line does it take the leftmost one.
   The other lines bend into the node with one elbow.
2. **A branch tip takes the leftmost free lane.** That is how a lane freed by an ended branch is
   reused.
3. **The first parent goes straight down** in the node's lane, so a branch keeps its lane for as
   long as it lives. Two branches forked from one commit keep separate lanes down to it.
4. **A merge line** (to a second or later parent) leaves the node sideways in its own row (one
   elbow) and then runs straight. It joins a line that already waits for the same parent (the
   nearest one). Otherwise it opens the free lane it can reach by crossing the fewest lines: the
   nearest free lane left or right, or a new lane at the right edge, the left one on a tie.
5. **A lane freed in a row is not reused in that same row.** So a line ending at a node and a line
   leaving it never meet in one lane, which would read as one line passing the node.
6. **Lines never move sideways between their two ends.** A pass-through segment always keeps its
   lane. There is no look-ahead and no compaction.
7. **Bad input is drawn, never refused.** A parent that never arrives (a shallow clone) keeps its
   line open to the last row; a repeated parent is a second line; a repeated commit is a new
   branch tip. With more lines open than lanes allowed, the extra lines fold into the highest lane,
   `MAX_LANE` (`u16::MAX - 1`).

### Worked examples

![Three small histories laid out by the lane rules: a branch and its merge, a freed lane reused, and an octopus merge](../assets/diagrams/graph-layout-example-light.svg#only-light)
![Three small histories laid out by the lane rules: a branch and its merge, a freed lane reused, and an octopus merge](../assets/diagrams/graph-layout-example-dark.svg#only-dark)

The three histories above are pinned by unit tests in
[`layout/lanes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/layout/lanes.rs).
Each panel has the test's name, the drawn lanes on the left and the test's expected text on the
right. Each commit is a numbered disc; a merge is a ring. Colours only tell lanes apart; they are
not the product's colour indices.

The drawing is enough to follow the examples. The text beside it is the tests' own notation, one
string per row, for readers who want to match a test: `|` is a line passing straight through a
lane, `*` a node, `M` a merge node, `^n` a line from lane `n` ending at the node, and `vn` a line
leaving the node towards lane `n`.

**A branch and its merge** (`a_branch_and_its_merge`). Commit 5 merges feature commit 3 into main
commit 4; both branches forked from 1. Input, newest first, as `id[parents]`: `5[4,3]`, `3[2]`,
`4[1]`, `2[1]`, `1[]`.

- Row `5`, text `M v0 v1`: a tip, so lane 0 (rule 2). The first parent goes straight down lane 0;
  the merge line to 3 opens lane 1, the nearest free lane (rule 4).
- Row `3`, text `|* ^1 v1`: 3 sits where its line waits, lane 1 (rule 1); its parent line continues
  down lane 1.
- Row `4`, text `*| ^0 v0`: 4 sits in lane 0, where main's line waits; lane 1 passes through.
- Row `2`, text `|* ^1 v1`: as for 3.
- Row `1`, text `* ^0 ^1`: both lines wait for 1. The one in lane 0 came from a first parent, so the
  node is in lane 0 and lane 1 bends in (rule 1).

**A freed lane is reused** (`a_lane_freed_by_an_ended_branch_is_reused`). Input `30[10]`, `31[10]`,
`10[9]`, `32[9]`, `9[]` gives `* v0`, `|* v1`, `* ^0 ^1 v0`, `|* v1`, `* ^0 ^1`. Tip 31 takes
lane 1; its line ends at 10, which frees lane 1. Tip 32 then takes lane 1 again (rule 2), instead
of opening a lane 2. A layout that never reuses lanes would be three lanes wide here and, on the
100,000-commit test history, thousands of lanes wide.

**An octopus merge** (`an_octopus_merge_opens_one_lane_per_extra_parent`). Input
`50[40,41,42,43]`, `41[40]`, `42[40]`, `43[40]`, `40[]` gives `M v0 v1 v2 v3`, `|*|| ^1 v1`,
`||*| ^2 v2`, `|||* ^3 v3`, `* ^0 ^1 ^2 ^3`. Each extra parent gets its own merge line and lane;
all four lines end at 40, in the first parent's lane.

Two more tests show the subtler rules. In
`a_lane_freed_at_a_node_is_not_reused_by_a_line_leaving_that_node` (`30[10]`, `31[10]`, `10[9,8]`,
`8[9]`, `9[]`), commit 10 frees lane 1 but its merge line to 8 opens lane 2 (`M ^0 ^1 v0 v2`), by
rule 5. In `the_node_takes_the_lane_of_its_own_branch_rather_than_a_merge_line` (`70[60,61]`,
`62[61]`, `61[60]`, `60[]`), commit 61 is awaited both by 70's merge line in lane 1 and by its own
branch's line from tip 62 in lane 2; it sits in lane 2 (`| * ^2 ^1 v2`), by rule 1.

## Why lines do not shift left

When a branch in the middle ends, its lane stays empty until a new tip or merge line takes it.
Shifting every line on its right one lane to the left would close the gap. Without look-ahead,
though, that shift has to happen inside one row, as a diagonal across every line to the right of
the gap.

The module documentation measured how much shifting would buy on generated 100,000-commit
histories. The widest row is already at most one lane wider than the most lines open in any row:
418 against 417 on the steady history, 384 against 384 on the narrowing one. The mean width is 7 to
13 % above the lines open. Shifting would not narrow the widest row at all; it would only fill
gaps, at the price of wandering lines and diagonal rows. So lanes stay fixed.

The code calls this the conservative choice and leaves the question to the maintainer. The
layout's contract still lets a pass-through edge change lane, so changing the rule later would not
break callers. The project's [open points](../project/open-points.md) record a related point,
decided on 2026-12-04 for after milestone 1: a side branch takes a new lane when another lane ends
on that same row (rule 5), which can make the graph a lane wider than needed.

## Colours

A line keeps one colour index from where it starts to the node it ends in, and a node has the
colour of the line it sits on, so a branch keeps one colour along its life. A merge line that joins
a waiting line takes that line's colour. A new line takes the next colour of a rotation over eight
indices that differs from the lines in the neighbouring lanes, from the line that last used the
lane and, for a merge line, from its node. The view maps the index to its eight-colour palette.

## What is stored, and how a window is filled

Per row, the layout keeps only its **lane changes**, encoded in a byte stream: a flag byte, the
node's lane relative to the previous node, and the other lanes ending at the node and the merge
lines' lanes, as small varints. A row in the same lane as the row above, with one line in and one
out, is the flag byte alone. No parent ids are kept. While pushing, an id-to-lane hash map finds the
lines waiting for each commit; its size follows the open lines, not the rows.

Every 256 rows the layout keeps a **checkpoint**: the colour byte of every lane (which also says
whether it is free) and two small counters. The interval is a trade-off: the module documentation
found that intervals from 64 to 1,024 rows moved the mean window time only from 22 to 30 µs, while
the checkpoints shrank from 1,120 KiB to 46 KiB. Replaying up to 255 rows costs about 3 µs; almost
all of a window's cost is producing its edges.

`fill_window(range, &mut RowWindow)` restores the checkpoint at or before the first wanted row,
replays the rows before the window without drawing, and then produces the window's rows. When the
window starts at or after the end of the previous one (and no further than the next checkpoint), it
simply goes on from there. Replay and push use one routine to apply a row, so a replayed row is
exactly the row that was pushed. The window is reused frame to frame; a warm fill allocates
nothing.

Each produced row is a `GraphRow` ([`graph.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/graph.rs)):
`node_lane: u16`, `node_color`, `is_merge`, and a slice of `Edge`s (6 bytes each: `from_lane`,
`to_lane`, `kind`, `color`). An edge's kind is `Through` (passes the row), `ToNode` (ends at the
node) or `FromNode` (leaves the node). Edges come in a fixed paint order a view may rely on:
pass-through lines by lane; then lines ending at the node, the node's own lane first; then lines
leaving the node in parent order.

**A contract checker**, `check_window` and `check_layout`
([`layout/check.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/layout/check.rs)),
verifies any layout's output. Each row's edges must touch its node where they should, no lane may
be above `MAX_LANE`, consecutive rows must join up, and nothing may enter the top of row 0. The
layout tests run their results through it.

### Measured cost

The module documentation records a benchmark of the layout alone (`tests/layout_bench.rs`, release
build, Apple M1 Pro, 2026-12-04). It used a seeded 100,000-commit history with about 400 branches
alive at once. These are component figures, not part of the official benchmark. The source writes
sizes in KB; its bytes-a-row figures show that it means binary kilobytes, so this page writes KiB.

| Measure | Value |
|---|---|
| `push_commit`, all 100,000 commits | 4.8 ms (48 ns each) |
| `fill_window`, 60 rows anywhere, mean (worst of 3,000) | 24 µs (43 to 92 µs) |
| `fill_window`, next page while scrolling | 21 µs |
| Encoded rows | 288 KiB (2.95 bytes a row) |
| Persistent memory, rows plus checkpoints | 701 KiB |
| Widest row against most lines open | 418 against 417 lanes |
| A naive layout that never reuses a lane | 7,770 lanes wide |

On the project's benchmark repository the same documentation gives 85 lanes at the widest row,
2.2 bytes a row, 310 KiB of layout, and 6.5 µs for a 60-row window. On one real repository of
41,000 commits it gives a widest row of 15 lanes for 14 lines open, at 1.35 bytes a row.
[`tests/layout_alloc.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/layout_alloc.rs)
fails if pushing 20,000 commits makes 100 or more allocations (3 were measured) or if a warm window
fill makes any.

## From rows to pixels

The graph view ([`crates/gitmedussa/src/graph/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/graph))
asks the layout only for the rows GPUI's `uniform_list` is about to draw. It paints them with
geometry computed by pure functions in
[`graph/geometry.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/geometry.rs),
which the tests check without a window: a row is 34 logical pixels high and a lane 30 wide, lines
are 2 pixels thick, and a commit's node is a 26-pixel disc with the author's initials. The full set
of sizes is in the [reference](reference.md#the-graph).

Rectangles snap to whole device pixels, so a 2-pixel line stays sharp at 1.25, 1.5 or 2 times
scaling. [`graph/paint.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/paint.rs)
paints straight segments and the merge dot as *quads* (filled rectangles GPUI draws as one
primitive). It paints the elbows of lines that change lane as stroked paths, one path per colour per
row (at most eight), so the number of draw calls does not grow with the number of bends. A normal
commit's node is not painted here: the initials disc is an ordinary element laid out in the row.

Three special markers are drawn by their own modules:

- the **snake head**, the head of the logo's snake in the lane's colour, which marks the
  uncommitted-changes row ([`graph/snake.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/snake.rs));
- its banded **tail**, which runs down from the head to the `HEAD` commit
  ([`graph/tail.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/tail.rs));
- the **stash head**, the snake head's outline only, on a stash row
  ([`graph/stash_head.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/stash_head.rs)).
  Its shape depends only on the scale factor, so it is built once per scale and shared by every
  stash row.

Their look is set by design records (see the [snake head and tail](../design/notes/snake-head-and-tail.md)
and the [stash head](../design/notes/stash-head-d2.md) notes).

**The one-column graph** ([`graph/view/narrow.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/view/narrow.rs))
is what the graph becomes beside an open diff: one line down the middle of a strip and a node for
every row, where a row's lane only picks the node's colour. It is the same `GraphView` with the
same session, scroll position, selection and text cache, drawn with other elements. Its rows are as
tall as the full graph's, so one scroll position serves both.

Until the user drags its edge, the graph column is as wide as the lanes loaded so far need, between
72 and 240 pixels, and a little wider when needed to show the snake's lane. A dragged column can be
72 to 720 pixels wide. How the graph chooses between its wide and compact layouts is on
[Interface layer](ui-gpui.md#wide-and-compact-layout).

## Limits and open questions

- **Real repositories.** The layout figures come from synthetic histories, plus one real repository
  of 41,000 commits in the module documentation. No large real repository (a kernel, a browser) is
  reported.
- **Very wide graphs.** `MAX_LANE` folding happens only at 65,534 lanes. What a user sees when
  more lanes are open than the column can show was not examined for this page.
- **Lines that do not shift left** remain an open question for the maintainer, as above.
- **Windows.** The painting rules (whole device pixels, one path per colour) have run in CI only on
  Windows; how they look at Windows' fractional scales has not been checked by hand for 0.5.1.
