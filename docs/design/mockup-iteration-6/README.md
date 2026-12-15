# Mockups for iteration 6

These are drawings to choose from, made before any product code is written. They follow what the
maintainer decided on 2026-12-15, and nothing in them is decided beyond that. Each lettered variant
can be answered by its letter. The variant listed first is the author's recommendation, and the
reason is given in one line. The open questions at the end are questions for the maintainer. They
are not decisions.

**Second round (2026-12-15).** The maintainer chose 1(b) variant A (the full-strength line), icon
style B (stroked, a closed eye for hidden) and tooltip style A (avatars and label chips). These are
fixed in every picture from now on. In the right-click menu, "Hide", "Solo" and "Show all" each
show their icon at the left of the text. The window pictures now show the existing collapse
controls, the tab bar and the toolbar as the code draws them. Picture 2b is new: the full D2 head,
turned to the right, for the one-column graph.

**Third round (2026-12-15).** Stash heads only. The maintainer found 2b D (30°) the best, but a
bit odd, and asked whether a tiny body could branch out of the lane: shorter than a lane, yet
popping out of it. Picture 2c draws that in the one-column graph, and picture 2d shows the stash
rows of the full graph upright, turned right, turned left, mixed, and as the tiny snake.

## Chosen by the maintainer

The maintainer's choices of 2026-12-15, in short. They are recorded as
[DES-0133](../../decisions/design/0133-open-divider-look.md),
[DES-0155](../../decisions/design/0155-stash-marker-tiny-snake.md) and the records they link.

- **Divider lines:** at full strength (1(b) variant A).
- **Icon style:** B (a closed eye for hidden, a viewfinder for solo).
- **Tooltip style:** A (small initials avatars and the graph's own label chips).
- **Stash marker, one-column graph:** sheet 2c variant D (a quarter arc, 6 pt body, head at 30°).
  The maintainer typed "D"; that it means 2c D is the orchestrator's reading.
- **Stash marker, full graph:** sheet 2d panel 6 (the tiny snake, mixed left and right).
  Softness at 100 % is accepted and is judged in the build.

## How they are drawn

Every picture is an HTML page in this folder. All the pages use `mockup.css` (the theme colours)
and `parts.js` (the window, the graph, the panels, the D2 head and the icons). The pages are
rendered to `png/` by `render.sh` with a headless Google Chrome. The repository, people, branches
and commits are invented (`demo-repo`), and the co-authors include "Claude Opus 5.5" and "Claude
Sonnet 5". All icons are our own drawings.

- **Sizes and colours** are taken from the code. The theme is `theme.rs`. The graph's row is 34 pt,
  lanes are 30 pt apart, avatars are 26 pt and the label chips are 20 pt high
  (`graph/geometry.rs`, `graph/view.rs`, `graph/columns.rs`). The one-column graph is described in
  `graph/view/narrow.rs` and the D2 head in `graph/stash_head.rs` and `graph/snake.rs`. The left
  panel has 28 pt rows (`shell/left_panel/draw.rs`), and the details panel is in
  `shell/commit_details/view.rs`. The menu is in `overlay/menu_view.rs`, the tooltip in
  `shell/commit_details/tooltip.rs`, and the status bar in `shell/status_bar.rs`. The history
  screen is in `history/list.rs` and `history/file_view/`, and the dividers in
  `shell/divider/handle.rs` and `graph/view/edges.rs`.
- **Text** is set in the system font and in Menlo. The application sets no UI font, so GPUI's
  default applies: `.SystemUIFont`, which is SF Pro on the Mac (`crates/gpui/src/style.rs:490` at
  the pinned revision `0b8d056`). The monospace font is `theme.rs` `MONO`.
- **Rasterising** is Chrome's, not GPUI's. Edges and the smoothing of text can differ by a pixel
  from the application.
- **100 %** pictures have one pixel per point, as on a Windows screen at 100 %. **200 %** pictures
  are rendered at a device scale of 2, as on a Retina Mac. **Zoom** pictures enlarge a 100 %
  render without smoothing. In them, each square is one screen pixel, which shows what survives at
  100 %.
- **The graph** in these drawings uses a simplified lane layout for the invented history. Its look
  is the product's, but its lane choices are not.

## The pictures

### 1. Divider lines

Decided: at rest, every draggable divider shows a 1-point line in the border colour. Under the
pointer it shows a 2-point accent line at 60 %, and while it is dragged a solid accent line.

| Picture | Files |
|---|---|
| (a) The whole window in the wide graph layout (header row, six columns): the panel dividers and the five column edges at rest. Window 1520 x 900. | [`png/1a-wide-100.png`](png/1a-wide-100.png), [`png/1a-wide-200.png`](png/1a-wide-200.png) |
| (b) The default window (1280 x 800) in the compact layout. There is no header, and the "resting marks" are 1-point lines down the whole graph view at the three edges. | Variant A: [`png/1b-compact-A-100.png`](png/1b-compact-A-100.png), [`png/1b-compact-A-200.png`](png/1b-compact-A-200.png). Variant B: [`png/1b-compact-B-100.png`](png/1b-compact-B-100.png), [`png/1b-compact-B-200.png`](png/1b-compact-B-200.png). A and B side by side, enlarged: [`png/1b-compact-A-B-100-zoom300.png`](png/1b-compact-A-B-100-zoom300.png) |
| (c) The file history screen: the history list's divider and the blame gutter's divider at rest. Window 1520 x 900. | [`png/1c-history-100.png`](png/1c-history-100.png), [`png/1c-history-200.png`](png/1c-history-200.png) |
| (d) Rest, hover and drag side by side, for a panel edge, a column edge and the blame gutter. | [`png/1d-states-100.png`](png/1d-states-100.png), [`png/1d-states-200.png`](png/1d-states-200.png), [`png/1d-states-100-zoom400.png`](png/1d-states-100-zoom400.png) |

Variants for (b) only:

- **A: a full-height line in the border colour. Chosen by the maintainer.**
- **B: the same line at half strength.** Not chosen; kept for the record.

The small green markers above the window pictures are not part of the window. They only point at
the dividers.

The window pictures keep every control that is there today, drawn from the code:

- **The collapse controls.** The left panel's is at the right end of the filter row, 10 pt from
  the panel's edge (`shell/left_panel/mod.rs:121-123`). The details panel's is at the right end of
  its 44 pt header, 8 pt from the edge (`shell/right_panel.rs:284-286`). Both are a 20 pt box with
  the 16 pt "window with a side bar" glyph (`shell/panel_strip.rs`, `SIDEBAR_LEFT` and
  `SIDEBAR_RIGHT` in `shell/left_panel/icons.rs`). The first round drew chevrons there, which was
  wrong.
- **The tab bar** (`shell/tab_bar.rs`): the tab with its close box and the "+" box.
- **The toolbar** (`shell/toolbar.rs`): the dimmed branch switcher and the dimmed tool buttons with
  the two rules between their groups, then Refresh, the search box and the dimmed "…" button.
- **The status bar** (`shell/status_bar.rs`): the folder, the branch, the commit count and the zoom
  "100%".

### 2. A small D2 stash head for the one-column graph (first round; the maintainer chose the full D2, see 2b)

[`png/2-stash-head-100.png`](png/2-stash-head-100.png),
[`png/2-stash-head-200.png`](png/2-stash-head-200.png),
[`png/2-stash-head-100-zoom600.png`](png/2-stash-head-100-zoom600.png)

Each variant is shown in the 44 pt strip next to today's dashed square, next to the full graph's
D2 as built, and as a vector at 800 %.

- **A: the full D2, unchanged, 12 pt (recommended).** The strip's stash node is already 12 pt,
  which is D2's own height, and at 100 % its eyes and three dashes stay separate pixels. One shape
  would serve both graphs.
- **B: small (10 pt), tongue only.** A 1.5 pt outline (2 px at 100 %, 3 px at 200 %), the solid
  crown, the three-dash jaw and the tongue.
- **C: small (10 pt), eyes and tongue.** At 100 % the eyes merge into the outline (see the zoom).
- **D: small (10 pt), outline only.** It is the crown and the dashed jaw alone.

### 2b. The full D2 head, turned to the right (second round)

[`png/2b-stash-turned-100.png`](png/2b-stash-turned-100.png),
[`png/2b-stash-turned-200.png`](png/2b-stash-turned-200.png),
[`png/2b-stash-turned-100-zoom500.png`](png/2b-stash-turned-100-zoom500.png)

The maintainer wants the full D2 head (12 pt) in the one-column graph, but turned to look right or
to the upper right, so that its tongue does not run into the strip's line. Each variant turns the
whole head about its middle. Each is shown in the strip with the line above and below and the open
diff beside it, next to today's dashed square and the upright D2. The sheet also shows each head in
the full graph's stash row, in case one shape should serve both graphs, and as a vector at 800 %.
The line above and below stops 2 pt from the head, as the 2 pt halo stops it at the other nodes.

- **A: due right (90°), with the dashed jaw turned to face down (recommended).** A quarter turn
  keeps every stroke on whole pixels, so it is as crisp at 100 % as the upright head. The solid
  crown stays on top, and the dashes face the line below, as the jaw faces the line upright.
- **B: due right (90°), jaw unchanged.** It is crisp at 100 %, but the dashes face left, away from
  the line, and the solid crown runs down the right side.
- **C: north-east (45°).**
- **D: a slight lean (30°).**
- **E: a strong lean (60°).**
- **F: 45° with the tongue at three quarters of its length.**

Which survive at 100 % (see the zoom): A and B do, with the outline, the three dashes, the eyes and
the tongue each on their own pixels. C to F do not survive well. At any angle that is not a quarter
turn, the 2 pt outline and its dashes smear across pixel edges, the eyes merge with the outline,
and the tongue becomes two or three grey pixels. At 200 % all of them read.

None of the turned heads touches the line or the diff. The tongue reaches at most about 10 pt right
of the line's middle (at 90°), and the strip's border is 21 pt away.

### 2c. The stash as a tiny snake in the one-column graph (third round)

[`png/2c-stash-tiny-100.png`](png/2c-stash-tiny-100.png),
[`png/2c-stash-tiny-200.png`](png/2c-stash-tiny-200.png),
[`png/2c-stash-tiny-100-zoom500.png`](png/2c-stash-tiny-100-zoom500.png)

A short body leaves the strip's line and ends in the full D2 head (12 pt), leaning to the right.
The strip's line runs on through the stash row, since the stash now branches off it instead of
sitting on it. Each variant is shown in the strip with the line above and below and the open diff
beside it, next to today's dashed square and 2b D (the head alone at 30°), and as a vector. The body
is measured from the edge of the 2 pt line to the chin. A lane is 30 pt wide, so none of these
bodies reads as a lane.

- **A: a quarter arc, about 8 pt, head at 30° (recommended).** It reads at once as a small snake
  rising out of the line, and the head sits 3.4 pt clear of the line, so nothing overlaps.
- **B: a quarter arc, about 10 pt, head at 30°.** It is clearer still at 200 %, but the head ends
  about 2 pt from the strip's right edge.
- **C: an S-curve, about 8 pt, head at 30°.** It leaves along the line, then bends out. At 100 %
  its lower bend merges with the line.
- **D: a quarter arc, about 6 pt, head at 30°.** This is the shortest of the three lengths (6, 8
  and 10 pt). The head is 1.4 pt clear of the line. At 100 % the head nearly touches the line, and
  the body is hard to see.
- **E: as A, with the body dashed (2 on, 1.5 off), the stash line style.**
- **F: as A, with the head at 45°.**
- **G: a level stub of about 3 pt, head due right (90°),** for comparison. Its tongue ends about
  1.7 pt from the strip's right edge.
- **H: a level stub on whole pixels, about 7 pt, head at 30°.** This is the snapping trick: the body
  runs level on whole pixels and turns into the chin only in its last point.

How short can the body be at 30°? The head reaches about 6 pt to the left of its middle. Measured
on the drawing, the head first clears the line with a body of about 5 pt, by 0.4 pt. A 4 pt body
makes the head touch the line, so 6 pt (D) is the shortest length that still shows a gap at 100 %.

Which survive at 100 % (see the zoom):

- **G survives whole.** Its head is a quarter turn, so it is as crisp as 2b A, and its body is
  level on whole pixels. But its tongue nearly reaches the strip's edge, and at 3 pt the body reads
  more as a neck than as a body.
- **H keeps a crisp body,** but its head smears exactly as 2b D does.
- **A, B and F** have bodies that step a pixel at a time, which is acceptable, but their heads
  smear like 2b D. In F the eyes merge with the outline.
- **D** smears the same way, and its short body almost disappears between the line and the head.
- **C** loses its lower bend in the grey line.
- **E is worse than a solid body.** At 100 % the dashes break into two or three loose dots that no
  longer read as a body.

Does a body make it better or worse? It is better for recognition: the head is off the line, so
the line no longer runs into the tongue or the outline. The shape also reads as a creature leaning
out, rather than as a blurred node on the line. A body does not fix the smear, because the smear is
in the head. Snapping helps only where a stroke is level or upright (H's body, G's whole head).
The one complete fix at 30° would be a hand-hinted shape for 100 %, drawn pixel by pixel. The
product does not do that for any shape today.

At 200 % every variant reads, and A, B and H look almost alike.

### 2d. Stash heads in the full graph (third round)

[`png/2d-stash-full-100.png`](png/2d-stash-full-100.png),
[`png/2d-stash-full-200.png`](png/2d-stash-full-200.png)

This is a history with five stashes among five lanes (`COMMITS2` in `parts.js`), drawn six ways.
In the full graph a stash starts its own lane, so in the tiny-snake panels the lane's own line
bends into the body.

1. Today's head, upright.
2. Turned right, 30° (2b D).
3. Turned left, 30°.
4. Mixed. **Rule drawn:** a head looks away from the nearest neighbouring lane in use in its row.
   When both sides are equally near, stash@{n} with an even n looks left and with an odd n looks
   right. In this history stash@{2} and stash@{4} look left and the other three look right.
5. The tiny snake from 2c A, all turned right.
6. The tiny snake, mixed by the same rule.

- **First choice: 5, if the tiny snake is taken for the one-column graph.** Both graphs would then
  show the same creature, and in the full graph the body is simply the stash's lane bending into
  its head.
- **Otherwise: 2.** One direction everywhere reads as one kind of mark, and the 30° lean was the
  maintainer's pick.

The mixed panels (4 and 6) look restless. The rule cannot mean much with this layout: a new lane
takes the leftmost free lane (a stash is a branch tip; `gitmedussa-core/src/layout/mod.rs:15`), so
the lane to the left of a stash is almost always in use. "Away from
the nearest lane" therefore turns nearly every head right, and only the tie rule makes a mix.
Turned left, the 30° tongue points at the lanes that are already busy.

### 3. Hiding and soloing a branch

| Picture | Files |
|---|---|
| The icons (eye, crossed eye, solo) at 400 % and at real size (14 pt) in left panel rows, in three styles | [`png/3a-icons-100.png`](png/3a-icons-100.png), [`png/3a-icons-200.png`](png/3a-icons-200.png), [`png/3a-icons-100-zoom600.png`](png/3a-icons-100-zoom600.png) |
| The left panel, the right-click menus (each item with its icon at the left of the text), the details panel and the status bar, in icon style B (chosen) | [`png/3b-places-100.png`](png/3b-places-100.png), [`png/3b-places-200.png`](png/3b-places-200.png) |

The places sheet has the following parts:

- **The left panel** with one row hovered (the eye shows at the row's right end, after the ahead
  and behind counts), two rows hidden (dimmed, each with a crossed eye) and one row soloed. "Show
  all" appears in the top row.
- **The same panel with only a solo.** The other branch rows are drawn dimmed. This is an open
  question, not a decision.
- **The right-click menu** on a branch row and on a label in the graph, with the items "Hide",
  "Solo" and "Show all".
- **The details panel** at its default width of 380 pt and at its minimum of 280 pt. A new row of
  the commit's branch labels sits under its header, and each label has its own eye and solo icon.
  The second label is drawn hidden.
- **The status bar** saying "2 branches hidden", and a proposed line for a solo.

Icon styles (the places sheet takes `?style=A` or `?style=C` to be drawn in another style):

- **A: stroked on the left panel's 24-point grid.** It matches the panel's existing icons and is
  the crossed eye the decision names. Not chosen.
- **B: a closed eye for hidden, a viewfinder for solo. Chosen by the maintainer.** It reads well
  at 100 %. In the menu, "Hide" carries the closed eye, "Solo" the viewfinder and "Show all" the
  open eye.
- **C: solid shapes.** They are heavier than everything else in the panel.

### 4. Tooltips

[`png/4-tooltips-A-100.png`](png/4-tooltips-A-100.png),
[`png/4-tooltips-A-200.png`](png/4-tooltips-A-200.png),
[`png/4-tooltips-B-100.png`](png/4-tooltips-B-100.png),
[`png/4-tooltips-B-200.png`](png/4-tooltips-B-200.png)

Each sheet has four parts:

- **(a)** The avatar in the full graph at the first moment, with the author only.
- **(a)** The same tooltip after the co-authors are read.
- **(b)** The "+2" chip, listing every branch and tag of the commit.
- **(c)** The one-column graph beside a diff, with the author lines first and then the labels.

Variants:

- **A: small initials avatars and the graph's own label chips inside today's tooltip box. Chosen
  by the maintainer.**
- **B: plain text lines** ("Author: …", "Co-authors: …", and a colour swatch before each label).

## What did not fit the real layout (open questions for the maintainer)

1. **The small D2 is not smaller than the node it replaces.** The one-column graph's stash node is
   12 pt (`graph/view/narrow.rs:39`), the same height as the D2 head (`graph/snake.rs:79`). The
   strip already draws the uncommitted snake head at full size
   (`graph/view/narrow.rs:138`). This is why variant A of picture 2 keeps the full D2.
2. **The tongue meets the strip's line.** The strip draws its grey line above every node except
   the first (`graph/view/narrow.rs:346`). The halo around a node (2 pt, `narrow.rs:41`) does not
   reach the tongue's tip, about 3.8 pt above the head. The drawings stop the line 2 pt above the
   tongue. This needs a choice in the build.
3. **The left panel has no header.** Its top row is the filter box, with the collapse control at
   the right end (`shell/left_panel/mod.rs:43` and `:123`, `shell/left_panel/draw.rs:52`). "Show
   all" is drawn in that row, so the filter box loses about 62 pt. At the panel's 180 pt minimum,
   the filter box would be about 72 pt wide.
4. **The details panel shows no branch labels today.** Its header holds the kind, the short id and
   the date (`shell/commit_details/view.rs:445`), and below it come the author, the message, the
   grid and the files. Where the labels row goes is the author's proposal: under the header,
   wrapping to two lines at both 380 and 280 pt.
5. **The panels and the history list already have their 1-point line at rest.** These are the
   borders of the left panel (`shell/left_panel/mod.rs:117`), the right panel
   (`shell/right_panel.rs:280`) and the history list (`history/view.rs:1076`). At rest, these
   dividers look as they do today. Only the graph's column edges and the blame gutter gain a new
   line.
6. **On a panel divider, the hover line is not on the resting line.** The grab strip is 6 pt
   inside the pane (`shell/divider/handle.rs:102`), and the 2 pt line sits in its middle
   (`handle.rs:131`). So the accent line shows 2 to 4 pt inside the pane, beside the 1 pt border,
   with a 1 pt gap. Picture 1(d) draws it as built.
7. **The blame gutter's grab strip covers its 3 pt colour band** (`history/file_view/gutter.rs:29`,
   and the history dividers note). The hover line therefore lies over the band. The drawings put
   the resting line on the first pixel after the band, between the band and the line numbers.
8. **A graph edge's 1 pt line cannot be centred on the edge at 100 %.** The strip is centred on
   the edge (`graph/view/edges.rs:71`). The drawings put the resting line on the pixel to the left
   of the edge.
9. **The wide layout needs a centre of at least 734 pt** (`graph/columns.rs:57`). The default
   window (1280 x 800) with both panels open has a 660 pt centre and is compact. The wide picture
   and the history picture therefore use a 1520 pt window, where the message column keeps its
   160 pt for this history's six lanes.
10. **The status bar's lasting notes are orange today** (`shell/status_bar.rs:91`, the modified
    colour). Hiding a branch is not a warning, so "2 branches hidden" is drawn in the text colour
    with the crossed eye. This is a proposal.
11. **A turned head loses the product's pixel snapping.** The built head snaps its bottom, its
    outline and its tongue to whole device pixels upright (`graph/stash_head.rs`). A quarter turn
    (2b A and B) keeps that, but any other angle cannot, which is why C to F blur at 100 %. The
    turned shape would also need its own box and halo in the strip, and the jaw moved in A is a
    new rule for where the dashes go.
12. **The tiny snake does not fit today's one-column stash node.** The strip's stash is a dashed,
    rounded `div` (`graph/view/narrow.rs:392`), 12 pt (`narrow.rs:39`), centred on the line
    (`narrow.rs:411`). The tiny snake needs a painted shape (a canvas, as `stash_marker` in
    `graph/stash_head.rs:269`) in a box that starts at the line and reaches 17.6 pt right of its
    middle for A (19.6 for B, 20.3 for G). The strip is 44 pt wide (`narrow.rs:27`) with the line's
    middle at 22, so A leaves about 4 pt and B about 2 pt. The lines above and below already meet at
    the row's middle (`narrow.rs:198`), so they can run on through the row.
13. **The tiny snake does not fit the full graph's stash box.** `stash_box` is symmetric about the
    lane's axis and only as wide as the head (`graph/stash_head.rs:231`, `half_w` at
    `stash_head.rs:211`). The view checks only half a mark's width against the graph column
    (`graph/view.rs:1556`). The tiny snake needs a one-sided box that reaches about 18 pt from the
    axis, past the 15 pt half-lane, into the neighbouring lane's half (12 pt short of its line). The
    stash lane's line must also start at the body's root, about 6 pt below the row's middle, not at
    the middle.
14. **A mixed rule needs the neighbouring lanes of the row,** which the row model has. A branch tip
    takes the leftmost free lane (`gitmedussa-core/src/layout/mod.rs:15`), so the rule mostly falls
    back to its tie-break (see 2d).
15. **Not covered by the decisions, and drawn as a guess or left out:**
    - what a solo does to the rows of other branches in the left panel (the second panel);
    - whether hiding and soloing at once is possible, and what the graph shows then (not drawn);
    - what the right-click menu offers on a tag's label, since tags cannot be hidden;
    - what the status bar says during a solo (a proposal is drawn).

## Re-rendering

Run `./render.sh` in this folder. It needs Google Chrome in `/Applications` and writes to `png/`.
`zoom.html` shows parts of a 100 % render enlarged. The query string of each zoom picture is in
`render.sh`.
