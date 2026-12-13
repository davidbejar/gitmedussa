# As built: the collapsible right panel (2026-12-10)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the collapsible right panel, from the iteration 3 table: the row "Right panel, collapsible", dated 2026-12-10, given here whole. Records this note serves: [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](../../decisions/design/0076-right-panel-collapsible.md), [DES-0077: Open: should collapsing the right panel switch the graph to its wide layout?](../../decisions/design/0077-open-layout-when-right-panel-collapses.md), [DES-0078: Open: a double click on the selected row clears and selects it again](../../decisions/design/0078-open-double-click-selected-row.md), [DES-0089: The right panel opens and closes in one frame, with no slide animation](../../decisions/design/0089-no-right-panel-slide.md).

## Right panel, collapsible (2026-12-10)

The maintainer asked: "Can we make the right panel collapsable with auto-collapse if no node is selected? In the case I saw that would allow the extra width to be visible and perhaps even more text of the commit messages." The decisions, in the words of the chosen options: when, "In this fix round"; collapsed shape, "A thin strip at the right edge"; strip content, "An arrow and a vertical label"; label, "\"Details\" (Recommended)"; manual toggle, "Yes, until the selection changes (Recommended)" (option text: clicking the strip opens the panel even with nothing selected, and a small arrow in the open panel's header closes it even with a commit selected; the manual choice holds until the next change of selection, then the automatic rule applies again); motion, "1. We may put slide in iteration 4 if I observe it being too ugly" (option 1 was: instantly, in one frame; settled on 2026-12-10: not built, see the decisions of iteration 4); clearing a selection, "Escape, and a click on the selected row (Recommended)" (option text: Escape first closes an open diff; pressed again, or with no diff open, it clears the selection and the panel collapses; clicking the already selected row also clears it); freed width, "To the commit message column (Recommended)" (the graph column keeps its own rule).

So the panel is open while a commit, a stash or the uncommitted-changes row is selected and collapsed to the strip while nothing is; the app starts collapsed; the panel opens again at its previous width; the strip has the tooltip "Show details".

Working choices of the build, not decisions of the maintainer:

- (1) the strip is 28 points wide, the whole of it clickable, with a left arrow 12 points from its top;
- (2) the label is written as stacked letters, one under the other, because the pinned GPUI paints text glyphs unrotated (its `svg` element can rotate, but the product has no asset source and the label would have to be drawn as outlines);
- (3) the arrow in the open panel's header points right, sits at the right end of the 44-point header, says "Hide details", and the commit details and uncommitted headers keep 36 points clear for it on their right;
- (4) the layout of the commit list (wide or compact) is chosen from the centre width the open panel leaves, so collapsing never switches it: no header comes or goes and the rows stay under the pointer, and the freed width goes to the message column (the labels column grows back to its own width first: at the default 1280-point window, with a wide history, from 138 to 184 points, and the message takes the other 306 of the 352);
- (5) Escape with nothing selected does nothing, so a panel opened by hand stays open;
- (6) only the first press of a click clears the selected row, so a double click leaves it selected; found in review, to be put to the maintainer: a double click on the selected row clears it on the first press and selects it again on the second, so the panel collapses and opens again and the commit's details are requested once more;
- (7) in the one-column graph beside a diff, a click on the selected row closes the diff and keeps the selection, as Escape's first step;
- (8) while the rows are frozen during a rebuild, Escape and a click on the selected row do nothing, as the arrow keys;
- (9) a refresh that removes the selected commit selects `HEAD`'s commit (as before), so the panel stays open, and a panel closed by hand opens again;
- (10) closing the panel by hand does not close an open diff;
- (11) the welcome screen and the error page show the strip too;
- (12) after a click on the strip or the arrow the keys go back to the graph (or to an open diff);
- (13) a jump from the left panel to the commit that is selected already changes no selection, so a panel closed by hand stays closed;
- (14) when the uncommitted-changes row goes while it is selected, `HEAD`'s commit is selected and the panel stays open (or opens again), and with no `HEAD` row the selection ends and the panel collapses;
- (15) while the panel is collapsed the reads of the uncommitted state go on, as they feed the graph's uncommitted row;
- (16) the window hands the graph its centre width every frame, so opening or closing the panel draws the graph once.

Choice (4) differs from what the build brief expected (a switch to the wide layout when the panel collapses): with it, at the default 1280-point window the wide layout and its column header no longer appear while the panel is collapsed. Open for the maintainer.
