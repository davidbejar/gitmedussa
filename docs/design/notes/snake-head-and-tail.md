# As built: the snake head and tail of the uncommitted-changes row (2026-12-10)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the snake head and tail of the uncommitted-changes row, from the iteration 3 table: the row "Work-in-progress node, snake head and tail (rework)", dated 2026-12-10, given here whole. Records this note serves: [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](../../decisions/design/0071-wip-snake-head-and-tail.md), [DES-0072: The snake keeps the colour of HEAD's lane, and its tail follows that lane](../../decisions/design/0072-snake-tail-follows-head-lane.md), [DES-0073: The graph column grows up to 360 points to show the snake's lane](../../decisions/design/0073-graph-grows-to-360-for-snake.md), [DES-0074: Should the graph grow to 372 points so that a twelfth snake lane shows fully?](../../decisions/design/0074-open-twelfth-snake-lane.md), [DES-0070: The uncommitted-changes row is marked by the logo's snake head instead of the ring (first version, replaced the same day)](../../decisions/design/0070-wip-snake-head-first.md).

!!! note "Changed since this was written"
    Three statements below no longer describe the application from 0.6.0 (iteration 6): the stash
    markers, the 240-point cap and the snake fallback. The text is kept as it was written; what
    changed is in [Changed in 0.6.0](#changed-in-060-2026-12-15) at the end of this page.

## Work-in-progress node, snake head and tail (rework) (2026-12-10)

The maintainer judged the first version on screen: "I think it doesn't look too much alike" to the logo. After two sheets of variants (mock-up sheets made for the decision, not kept in the repository) the decisions, verbatim. Tongue colour: "The lane's colour, as in the logo (Recommended)". After sheet 1: "The best tongue is H, the best head is A, but I think the bottom of the head, the part that connects to the body looks weird on that oval finish, instead should have some other shape, maybe much less oval, or maybe convex or not sure, give me more designs preserving the tongue of H and the head size of A." and "Or maybe the head of A, but with a body like in B, but it is not a neck, it is the whole tail, and it goes until the node/circle of the last commit." After sheet 2: head shape "As in J", tail "Banded, tapering (Recommended)" (thick at the head, about 7 points, thin at the commit, about 2 points, in solid segments with small gaps; keeps the "not committed yet" meaning and stays light), priority "Balanced (Recommended)".

Built: the head of panel J, a shield with rounded shoulders and a nearly flat bottom as wide as the tail, 12 points wide and 12 high (the outline is the logo's head as quadratic curves, scaled); a forked tongue of 3.3 points above it (stem 1.9, fork 1.4, spread 1.1 each side, stroke 1.0, round caps) in the lane colour; two round eyes of 1.2 points radius in the background colour; the tail in the lane colour from the flat bottom down the lane to the circle of the commit the changes hang from, 7.2 points wide at the head narrowing to 2.2, in solid bands of 8 points with gaps of 3. The same in the one-column graph.

Only the uncommitted-changes row gets it; stash rows keep their dashed circles; every other link is untouched.

Working choices of the build, not decisions of the maintainer:

- (1) the tail narrows from 7.2 to 2.2 points over at most 85 points (the length the mock-up showed for a commit three rows down), or over the distance to the edge of the commit's circle when that is shorter, so it is thin where it reaches the circle in every layout (a commit in the next row gets a taper of 17 points); it then keeps 2.2 points, still banded, to the commit; the width and the bands are functions of the distance from the head alone, so every row paints its own piece and the bands meet across rows;
- (2) a band is a plain rectangle of the width at its start, so the first band is as wide as the flat bottom of the head (the mock-up drew narrowing trapezoids; at the far end of a band the rectangle is wider by 40 / taper points: 0.47 for the full 85-point taper, under a quarter point on each side, and up to 2.35 for the shortest, 17-point taper of a commit in the next row) and each band is one quad; band widths are snapped to whole device pixels of the parity that keeps the band centred on the lane, so at 100% scaling the first band is 8 pixels, not 7.2;
- (3) when the commit is in another lane the tail goes down the column, then across the commit's row at mid-height with the same square corner the dashed link had, bands and taper continuing along the path, the band at the corner reaching back half its width to fill it;
- (4) the first band starts at the bottom of the head, about 1.8 points lower than on the sheet;
- (5) the one-column graph uses the same sizes;
- (6) while `HEAD`'s commit is not loaded, the snake's column is the widest row loaded so far, and it is worked out again when `HEAD`'s row comes in (it can move while the batches arrive; it is not frozen), but the graph column is not widened for it until `HEAD`'s row is in, so loading does not widen and narrow it;
- (7) a column that does not fit the graph cell (the user dragged the column narrower, or the lane is beyond the 360 points below) falls back to the last visible lane, where the tail may run along commit lines and behind their circles.

The approved mockup still shows the old circle and is not changed.

How it looks on macOS and on Windows is judged by the maintainer in the running app.

After it was built the maintainer saw a real capture and said: "The design looks good but the mock has an error, the snake comes from a branch that has a yellowish color, so the snake should follow that color, in the mock it is blue."

The explanation: the uncommitted changes hang from the checked-out commit, so the snake takes the colour of that commit's lane (`main`, blue); the colour was right and the path was wrong.

In a wide history the graph column was capped at 240 points (seven lanes), the snake's lane did not fit, and the tail was drawn on the last visible lane, the yellow branch's, passing behind that branch's circle (the earlier dashed link did the same).

Decision: "Fix the path, keep the colour (Recommended)" (2026-12-10).

Width decision (2026-12-10): "Grow, up to 360 points (Recommended)" (option text: the graph column grows just enough to show the snake's lane, to at most 360 points, twelve lanes; beyond that the old fallback applies (last visible lane, may overlap), as a documented limit).

As built: the automatic graph width is the larger of the history's own width (cap 240) and the width that shows the snake's lane, at most 360; 360 points show eleven lanes fully (columns 0 to 10), so a snake lane at column 11 or further right uses the fallback, and twelve lanes would need 372 points (open for the maintainer). A width the user dragged still wins.

What gives way when the graph grows by up to 120 points, as the budget decides: in the wide layout the message column shrinks first, down to its 160 points, and only then is the graph cut back (at a centre of 1000 points the message goes from 258 to 160 and the graph is cut from 360 to 338; the labels and the columns on the right keep theirs); in the compact layout the labels column shrinks first, down to 40 points (at 660 points from 138 to 40, which hides most branch chips), then the graph, to 36 points; the message column never goes below 160 points in either layout.

While `HEAD`'s commit is not loaded, the snake's lane does not widen the graph (the width is what it was before: the lanes loaded so far, at most 240, with the snake's column counted among them); once `HEAD`'s row is in, the graph grows to show the exact column once.

## Changed in 0.6.0 (2026-12-15)

Added in iteration 6; the text above is unchanged.

- **Stash markers.** Stash rows no longer have dashed circles, nor the outlined snake head of
  [DES-0112](../../decisions/design/0112-stash-rows-lesser-snake-head.md) on its own: in both graphs
  a stash is marked by a tiny snake, a quarter-arc body that leaves the lane sideways and ends in
  that head, turned 30 degrees ([DES-0155](../../decisions/design/0155-stash-marker-tiny-snake.md)).
  The one-column graph's dashed square is gone.
- **The graph column's width.** The automatic width is no longer capped at 240 points for the
  history and 360 for the snake's lane: every lane, history and snake alike, grows the column to at
  most 360 points (eleven lanes), and a lane further right is drawn in its real place and clipped
  behind the message column until the column's edge is dragged
  ([DES-0074](../../decisions/design/0074-open-twelfth-snake-lane.md), `GRAPH_AUTO_MAX` in
  `graph/columns.rs`).
- **The fallback** of working choice (7), the snake drawn on the last visible lane, is gone with it.
