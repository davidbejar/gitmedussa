# As built: the lesser snake head on stash rows, "D2" (fix round 0.5.1)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the lesser snake head of a stash row, from the iteration 3 table: the row "Stash rows, a lesser snake head (fix round 0.5.1)", dated 2026-12-12, given here whole. Records this note serves: [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](../../decisions/design/0112-stash-rows-lesser-snake-head.md), [DES-0129: Should the one-column graph beside a diff get the D2 stash head too?](../../decisions/design/0129-open-narrow-graph-d2.md).

## Stash rows, a lesser snake head (fix round 0.5.1) (2026-12-12)

Maintainer's decision, 2026-12-12, form "D2" of the mock-up sheet: a stash row's dashed square becomes the uncommitted head's own shape at its full size (12 points high), as an outline only, 2 points wide, in the lane colour; the interior is the same dark colour the square had; the crown is solid from cheek to cheek; the jaw is dashed in three dashes that meet the crown with no gap; the tongue is forked and points up; two eyes in the lane colour; the normal solid lane line leaves from the chin.

The uncommitted row keeps its filled head and thick dashed body.

As built, the numbers of the mock-up script: the outline's centre line is the head's curves scaled by (12 - stroke) / 12, so the stroke fills the 12 points; the cheek is where the centre line reaches 7 / 12 of the head's height; eyes 2.1 points from the lane and 6.3 below the outer top, radius 1.0; the tongue is the uncommitted head's (stem, fork, spread, stroke 1.04) on the outer top.

The curves and the tongue come from the same constants and function as the uncommitted head (`snake.rs`).

The head's bottom is on a whole device pixel, centred on the middle of the row; the outline and the tongue are whole device pixels wide (at least one), and the tongue is moved half a pixel when its width and the lane line's width differ in parity, so that it stands on whole pixels.

The head is built once per scale and shared by every stash row; a row only moves it.

Working choices, not decisions:

- (1) the mock-up's rule for the number of dashes (5 on, 2 off) gives three dashes of about 3.9 points at scales 1, 1.5 and 2 (the jaw is about 16 points long) and two dashes at 1.25, so the number is fixed at three with 2 points between them, and the dashes come out 3.7 to 3.9 points long, not 5; at 100% scaling a dash is 4 pixels with 2 pixels between;
- (2) the dashes and the crown have flat ends so that they meet exactly on the cheeks;
- (3) the one-column graph beside a diff keeps its small dashed square for stashes (its marker is a smaller, separate drawing); *changed in 0.6.0: the square is gone, and both graphs mark a stash with the tiny snake of [DES-0155](../../decisions/design/0155-stash-marker-tiny-snake.md)*;
- (4) the box of the head is about 14 points wide and from the tip of the tongue (about 7.2 points from the top of the row) to the chin.

Painting is not observable on the test platform: the paths were not seen on a screen.

Follow-up: the outline has six flat pieces per curve (it had four), so no corner between two pieces turns more than 18 degrees (it was about 25, a faint facet of about 0.9 px on a 2x display); a test states the deviation bound and the turn bound. The shape is still built once per scale.

To look at: the Mac at 2x and Windows at 100% and 125%: the outline is crisp, three separate dashes are visible, the tongue is not cut by the row above, the lane line leaves the chin without a gap.
