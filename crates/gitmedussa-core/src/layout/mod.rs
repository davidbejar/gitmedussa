//! The lane layout of the commit graph: [`LaneLayout`], an incremental
//! [`GraphLayout`](crate::GraphLayout), and a checker for the layout contract ([`check_window`],
//! [`check_layout`]) that any layout's output can be run through.
//!
//! # The lane rules
//!
//! Commits arrive in display order (children before parents) and each row is final when it is
//! pushed, so every rule looks only at the rows above. A *line* is the link from a commit down
//! to one parent; while it is open it waits in one lane for that parent.
//!
//! 1. **A commit's node goes where its lines wait.** When lines wait for the commit, they all end
//!    at its node. The node takes the lane of a line that came from a child's *first* parent (its
//!    own branch), the leftmost of those; only when every waiting line is a merge line does it
//!    take the leftmost one. The other lines bend into the node (one elbow, in this row).
//! 2. **A branch tip takes the leftmost free lane.** That is how a lane freed by an ended branch
//!    is reused.
//! 3. **The first parent goes straight down** in the node's lane, so a branch keeps its lane for
//!    as long as it lives. Two branches forked from one commit keep separate lanes down to it.
//! 4. **A merge line** (to a second or later parent) leaves the node sideways in its own row
//!    (one elbow) and then runs straight. It joins a line that already waits for the same parent
//!    (the nearest one), else it opens the free lane it reaches by crossing the fewest lines: the
//!    nearest free lane on the left or on the right, possibly a new lane at the right edge, the
//!    left one on a tie.
//! 5. **A lane freed in a row is not reused in that row**, so a line ending at a node and a line
//!    leaving it never meet in one lane (that would read as one line passing the node).
//! 6. **Lines never move sideways between their two ends**: a `Through` edge always keeps its
//!    lane. No look-ahead and no compaction (see below).
//! 7. **Bad input** is drawn, never refused: a parent that never arrives (shallow clone) keeps its
//!    line open to the last row; a parent that came before its child is such a parent; a repeated
//!    parent is a second line; a commit that names itself opens a line to a later copy; a repeated
//!    commit is a new branch tip. With more lines open than lanes allowed, the extra lines fold
//!    into the highest lane ([`MAX_LANE`](crate::MAX_LANE), or [`LaneLayout::with_max_lane`]).
//!
//! The pictures show rows top to bottom, newest first; `*` is a node, `M` a merge.
//!
//! ```text
//! A merge and a fork: one clean elbow each.
//!
//!   M-.    merge: the line to the feature leaves the node sideways
//!   | *    feature
//!   * |    main
//!   | *    feature
//!   *-'    fork point: the feature's line bends into its parent
//!
//! The node takes its own branch's lane, not the merge line's.
//!
//!   M-.      merge into main; its line to f1 opens lane 1
//!   | | *    f2, a later commit on the feature (a tip, lane 2)
//!   | '-*    f1 sits in its branch's lane 2; the merge line bends in
//!   *---'    fork point
//!
//! Lane reuse (rule 2), against a layout that never reuses a lane.
//!
//!   never reuse        this layout
//!   *        a2        *      a2
//!   | *      b1        | *    b1
//!   *-'      a1        *-'    a1     b ends: lane 1 is free
//!   |   *    c1        | *    c1     c starts in lane 1 again
//!   *---'    a0        *-'    a0
//! ```
//!
//! # Why lines do not shift left to close gaps
//!
//! When a branch in the middle ends, its lane stays empty until a new tip or merge line takes
//! it. Shifting every line on its right one lane left would close the gap, but without
//! look-ahead it has to happen in one row, as a diagonal across every line right of the gap:
//!
//! ```text
//!   fixed lanes (this layout)       shifting left (not done)
//!   * | |                           * | |
//!   *-' |      b ends               *-' |
//!   *   |                           *  /       every line right of the gap moves
//!   *   |                           * |
//! ```
//!
//! Measured on the generated histories (figures below), fixed lanes are already close to the
//! narrowest possible: the widest row is one lane wider than the most lines open in any row
//! (418 against 417, and 384 against 384), and the mean width is 7 % (steady history) to 13 %
//! (history narrowing with depth) above the lines open in each row. The gaps are where the history
//! narrows going down, and there they can be large: in the worst row 355 lanes above the lines
//! open (steady history, near its oldest end), and 3.8 % (steady) and 6.8 % (narrowing) of rows
//! are more than a quarter wider than their lines open. Shifting would not narrow the widest row
//! at all; it would fill those gaps at the price of wandering lines and diagonal rows. So lanes
//! stay fixed, the conservative choice, and the question is open for the maintainer. The contract
//! still allows a `Through` edge to change lane if this is revisited.
//!
//! # Edge order in a row
//!
//! Paint order, which a view may rely on: the pass-through lines by lane; then the lines ending
//! at the node, the node's own lane first, then the others by lane; then the lines leaving the
//! node in parent order (the first parent's line, straight down, then one per further parent).
//!
//! # Colours
//!
//! A line keeps one colour index from where it starts to the node it ends in, and a node has the
//! colour of the line it sits on, so a branch keeps one colour along its life. A merge line that
//! joins a waiting line takes that line's colour. A new line (a branch tip, or a merge line in a
//! free lane) takes the next colour of a rotation over `0..`[`LANE_COLORS`] that differs from the
//! lines in the lanes on either side, from the line that last used the lane, and, for a merge
//! line, from its node. The view reduces the index modulo its palette; with a palette of at
//! least [`LANE_COLORS`] colours (the mockup has eight) neighbours stay apart.
//!
//! # What is kept, and how a window is filled
//!
//! Per row the layout keeps only its lane changes, encoded in a byte stream: a flag byte, the
//! node's lane relative to the previous node, and the other lanes ending at the node and the
//! merge lines' lanes, as small varints. A row in the same lane as the row above with one line in
//! and one out is the flag byte alone; the average on the 100,000-commit histories is 2.6 to 3
//! bytes per row. No parent ids are kept. Every [`DEFAULT_CHECKPOINT_INTERVAL`] rows (256) it
//! keeps a checkpoint: the colour byte of every lane (which also says whether it is free) and two
//! small counters.
//!
//! `push_commit` turns the ids into the row's lane changes (an id-to-lane hash map finds the
//! lines waiting for a commit), appends them to the stream and applies them to its lane state.
//! `fill_window` restores the checkpoint at or before the window, replays the rows before the
//! window without drawing, and draws the window's rows. When the window starts at or after the
//! end of the last one (and no further than the next checkpoint), it goes on from there instead.
//! A window that overlaps the last one (scrolling by a row) replays from the checkpoint; that
//! costs the same as a jump, because replay is about 3 µs of a fill's 24 µs. Both use the same
//! routine to apply a row, so a replayed row is the row that was pushed.
//!
//! # Measured figures
//!
//! Release build, Apple M1 Pro, 2026-12-04, `tests/layout_bench.rs` (best of 7 for push, mean
//! and worst of 3,000 random 60-row windows; the worst varies between runs, so its range over
//! runs is given), on two seeded 100,000-commit histories: *steady*
//! (about 400 branches alive at once; 9,094 merges, 137 of them octopus; 11 roots) and
//! *narrowing* (from 1 live branch at the oldest commit to 400 at the newest).
//!
//! | | steady | narrowing |
//! |---|---|---|
//! | `push_commit`, all 100,000 | 4.8 ms (48 ns each) | 4.4 ms |
//! | `fill_window`, 60 rows anywhere: mean (worst of 3,000) | 24 µs (43 to 92) | 14 µs (28 to 40) |
//! | `fill_window`, next page when scrolling (no replay) | 21 µs | 9 µs |
//! | `fill_window`, scrolling by one row (replays from the checkpoint) | 24 µs | 17 µs |
//! | encoded rows | 288 KB (2.95 B per row) | 254 KB (2.6 B per row) |
//! | checkpoints (allocated) | 189 KB | 105 KB |
//! | persistent memory (allocated: rows plus checkpoints) | 701 KB | 361 KB |
//! | working state (grows with open lines, not rows) | 12 KB | 24 KB |
//! | width, max / mean (median), lanes | 418 / 404 (408) | 384 / 217 (219) |
//! | lines open, max / mean (the lower bound) | 417 / 377 | 384 / 191 |
//! | naive layout that never reuses a lane, max / mean | 7,770 / 4,266 | 7,530 / 4,040 |
//!
//! A window's cost is almost all drawing: 60 rows of about 400 lines are 24,000 edges, while
//! replaying up to 255 rows from a checkpoint costs about 3 µs. Checkpoint intervals from 64 to
//! 1,024 moved the mean window time only from 22 to 30 µs and the checkpoints from 1,120 KB to
//! 46 KB; 256 is the default. Checkpoints grow with the width: one byte per lane each. Pushing
//! 20,000 commits in the steady state made 3 allocations (the stream, the checkpoints and the
//! index growing); a warm window fill makes none (`tests/layout_alloc.rs`).
//!
//! On the project's benchmark repository (`gitmedussa-testrepo`, 100,000 commits, 400 branches;
//! its `git log --all --date-order`), measured by the package review the same way: all pushes
//! 4.5 ms; a 60-row window 6.5 µs on average (worst of 3,000: 24 µs), 8 µs just before a
//! checkpoint; 2.2 bytes per row, 310 KB persistent. Widest row 85 lanes, mean 69. Against the
//! lines open as counted above (each child's first-parent line its own): 84, mean 62.4 (8.8 % of
//! rows more than a quarter wider). Against the distinct parents awaited (lines to one parent
//! merged, which this layout does not do, by rule 3): 79, mean 59.2. On a real repository with
//! 41,000 commits: widest row 15 lanes for 14 lines open, 1.35 bytes per row.

mod check;
mod lanes;

pub use check::{check_layout, check_window, LayoutViolation};
pub use lanes::{LaneLayout, LayoutMemory, DEFAULT_CHECKPOINT_INTERVAL, LANE_COLORS};
