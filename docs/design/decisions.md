# Design decisions

Decisions taken by the maintainer during the design round interviews. This file is the source for
every design and build brief. A decision changes only when the maintainer says so, and the change
is recorded here.

Background research: [early GitKraken features and design](../research/early-gitkraken-features-and-design.md).

## Product

| Topic | Decision | Date |
|---|---|---|
| Name | gitMedussa. The double "s" is intentional. | 2026-11-30 |
| Platforms | Windows and macOS. Linux carries no weight in decisions. | 2026-11-30 |
| Licence | GPL-3.0, public repository. | 2026-11-30 |
| Performance target | Lightning fast at roughly 100,000 commits and hundreds of branches. | 2026-11-30 |
| Most valued capabilities | Multi-branch commit graph; right-click commit actions; diff, blame and file history; drag-and-drop branch actions. | 2026-11-30 |

## Feature vision

The roadmap will split this into iterations; this is the whole intended surface.

| Topic | Decision | Date |
|---|---|---|
| Base scope | The 2016 core of early GitKraken plus its 2016 to 2017 refinements. Core: commit graph, right-click menus, drag-and-drop, staging by file, hunk and line, diff, file history and blame, stash, merge conflict tool, undo and redo. Refinements: fuzzy finder and command palette, tree view, branch folders, left-panel filter, multi-select, commit search. | 2026-11-30 |
| Later-era extras included | Repository tabs; split and inline diff modes; word-level diff; interactive rebase. | 2026-11-30 |
| Not in the vision | Git Flow, submodules, Git LFS, Git hooks, profiles. | 2026-11-30 |
| Integrations | Pure Git with no accounts or sign-in: any remote through the user's existing Git credentials and SSH keys. Hosting integration (pull requests and similar) is a later roadmap item. | 2026-11-30 |

## Look and feel

| Topic | Decision | Date |
|---|---|---|
| Visual style | Faithful in spirit to early GitKraken, modernised: same layout, graph style and mood, redrawn with a present-day finish and our own palette, typeface and icon set. | 2026-11-30 |
| Themes | Dark only. | 2026-11-30 |
| Graph row | Early style (branch labels, graph with avatar nodes, message, relative date) by default; author, date and SHA columns can be switched on. | 2026-11-30 |
| Brand assets | gitMedussa's own. GitKraken's name, logo, mascot, icons and images are never used. | 2026-11-30 |
| Design review format | Interactive HTML mockup, iterated until approved. It is a design prototype and implies nothing about the final technology. | 2026-11-30 |
| Main window | The main window mockup (tabs, toolbar, left panel, commit graph, right panel, palette and typeface) is approved as the look and feel. | 2026-11-30 |
| Logo | Approved: concept D. A green Medusa face (curved inverted triangle, almond eyes, no mouth) with five multicolour snake-lanes rising upward, pink and blue crossing and swapping places, each ending in a small snake head in its lane colour with a forked tongue. Wordmark: "git" in green, "Medussa" in bold white (Inter). Artwork: [docs/design/logo](logo/README.md). | 2026-11-30 |
| Screens and interactions | The mockups of the right-click and drag-and-drop menus, the diff view (unified, split, inline, word-level), file history and blame, the merge conflict tool, interactive rebase, and the fuzzy finder and command palette are approved as designed. The blame file view is left as drawn; panel widths are tuned in the real application. Sources: [docs/design/mockup](mockup/README.md). | 2026-11-30 |
| Commit menu | "Edit commit message" stays in the commit and branch menus, as in the original. | 2026-11-30 |

The mockup sources are in [docs/design/mockup](mockup/README.md).

### Logo

The maintainer's brief, verbatim:

> the icon wuold be a Medussa, the greek mythological creature, so where gitkraken has a kraken
> with many legs, gitMedussa has a medussa with many snakes like the legs of the kraken... the
> snakes, yet will have to look like going upwards as oposed as in all directions as it is
> typicaly decipted, and as oposed as going downwards in the kraken of gitkraken, but the idea is
> to resemble the branches graphically, like in gitkraken

## Iteration 1: opening a repository

Decided in the interview before iteration 1. The roadmap puts these parts into iterations in
[docs/roadmap.md](../roadmap.md).

| Topic | Decision | Date |
|---|---|---|
| Commit order | By date, newest first, like GitKraken. | 2026-12-04 |
| Avatars | An initial or two in a coloured circle, for now. Fetching pictures is decided in a later iteration, and would be off by default. | 2026-12-04 |
| Opening a repository | With the system folder picker, from a welcome screen, or by a path on the command line. No drag and drop yet. | 2026-12-04 |
| Iteration 1 window | It draws every part of the Main mockup. A part that does not work yet is shown disabled. | 2026-12-04 |

## Iteration 2: commit details and the diff views

Decided in the interview before iteration 2. The roadmap puts these parts into iterations in
[docs/roadmap.md](../roadmap.md).

| Topic | Decision | Date |
|---|---|---|
| Write controls on a commit's diff | Stage, Discard, hunk and line controls are drawn disabled. | 2026-12-04 |
| File list | Both Path and Tree views, with a switch between them. | 2026-12-04 |
| Binary files and images | A message with the old and new size and the Git hash of each side. MD5 is computed on a click ("Compute MD5"). No image preview yet. | 2026-12-04 |
| Very large diffs | Not loaded until the user chooses "Load anyway". | 2026-12-04 |
| Commit details extras | Click a parent to jump to it; copy the hash; lines added and removed per file. Keyboard up/down in the file list was not chosen. | 2026-12-04 |
| View choices | Diff mode, word diff, ignore whitespace and Path/Tree are remembered until the program quits. Remembering across restarts comes in a later iteration. | 2026-12-04 |
| Copy button on the commit-graph hint | A copy button only. gitMedussa does not run the command. | 2026-12-04 |
| Opening another repository | File > Open Repository, Cmd+O / Ctrl+O, the "+" beside the tab, and "Close repository", which returns to the welcome screen. Tabs come in iteration 4 (decisions of 2026-12-10 below). | 2026-12-04 |
| Graph layout tuning | Messages cut short and lanes wider than needed come after milestone 1, not in iteration 2. | 2026-12-04 |

### Built in iteration 2: proposals the maintainer confirms

Choices the authors made where the mockup is silent or the build differed. All are in use.

| Topic | Choice taken | Date |
|---|---|---|
| Long lines in the diff | PROPOSAL: horizontal scrolling, where the mockup wraps lines. This came from an error in the main agent's brief and was kept on the reviewer's advice. The maintainer decides. Stays as it is for now, not changed in iteration 3 (2026-12-06). | 2026-12-05 |
| Diff fonts | PROPOSAL: Menlo (macOS) and Consolas (Windows), not JetBrains Mono. | 2026-12-05 |
| Hunk header and hatch | PROPOSAL: no function name after `@@`; the hunk header always prints `,1`; the hatch has 7 px stripes at 45 degrees (mockup: 5 px at 135); a glyph instead of the SVG status marker. | 2026-12-05 |
| Disabled controls | PROPOSAL: no "Stage picked", no trash icon and no pill on the hunk header. | 2026-12-05 |
| One-column graph beside the diff | Not built. Recommended as a package of its own. Now in iteration 3 (decided 2026-12-06). | 2026-12-05 |
| Whole-file switch | PROPOSAL: converts in the background for large files. The reviewer recommends a synchronous conversion (about 1 ms at 1,000,000 lines). | 2026-12-05 |
| Word marks | PROPOSAL: words inside strings and comments are marked (the mockup treats each as one token). | 2026-12-05 |
| Details panel layout | PROPOSAL: fixed header, scrolling message block, separately scrolling file list (the mockup scrolls one column). Folder rows are 28 px (mockup 26). | 2026-12-05 |
| Path/Tree switch | PROPOSAL: the mockup's commit panel has none (only staging has). The Tree view follows the staging tree, flat, one row per folder with its full path. | 2026-12-05 |
| Added to the details panel | PROPOSAL: a Committer row when it differs from the author, the author's UTC offset in the long date, per-file line counts, notes for symlink, submodule, mode and type changes. "Stash" never shows, because stash refs are not loaded. No "Copied" feedback on the copy button. | 2026-12-05 |
| Words of the diff states | PROPOSAL: the authors wrote the text of the too-large, unchanged, missing, failed and MD5-failure states, because the mockup draws only the text diff. The failed state is a red box, possibly louder than wanted. The strings are in `crates/gitmedussa/src/diff/messages.rs`. | 2026-12-05 |
| Keys | PROPOSAL: a click in the panel while a diff is shown gives the keys to the diff, so that Escape closes it. | 2026-12-05 |
| Opening on Windows | PROPOSAL: no native menu bar in the pinned GPUI; Ctrl+O and the tab "+" open, the tab "×" closes. | 2026-12-05 |

## Iteration 3: left panel, uncommitted changes, automatic refresh

Decided in the interview of 2026-12-06. Full text and work packages are in
[docs/roadmap.md](../roadmap.md). Items marked PROPOSAL are the working choice until the maintainer
confirms them.

| Topic | Decision | Date |
|---|---|---|
| Left panel content | The whole left panel of the Main mockup: four sections (Local, Remote, Stashes, Tags) with real counts, sections that fold, a group row per remote, branch folders (names with `/`), the filter box, and a tick on the checked-out branch. | 2026-12-06 |
| Click | One click on an item scrolls the graph to its commit, selects it and shows its details. A click on a folder or a remote group folds or opens it. A double-click does nothing until checkout exists (milestone 2). | 2026-12-06 |
| Filter | Case-insensitive "contains" on the full name, across all four sections. Folders holding a match open by themselves, a section with no match says "No matches", and the counts keep showing totals. | 2026-12-06 |
| Order | Branches and folders by name, folders before branches; tags by version number, highest first; stashes newest first. The checked-out branch keeps its alphabetical place. | 2026-12-06 |
| Folding | On first open, Local is open with its folders open, and Remote, Stashes and Tags are folded. What the user folds is remembered until the program quits, not saved to disk. | 2026-12-06 |
| Detached HEAD | A row "HEAD (detached at <short hash>)" with the tick, at the top of Local, not counted in the Local count. | 2026-12-06 |
| Ahead and behind | Counts for every local branch that tracks a remote, computed in the background after the panel is drawn. If this takes more than 500 ms for 500 branches on the 100,000-commit data, only the checked-out branch gets counts, and the report says so. | 2026-12-06 |
| Remote `HEAD` pointer | PROPOSAL: the remote's own `HEAD` pointer (`origin/HEAD`) is not listed. | 2026-12-06 |
| Stash rows | Each stash is its own row in the graph, attached to the commit it was made on, as the mockup draws it (a dashed square). The stash's internal helper commits are never drawn. | 2026-12-06 |
| Stash details | Selecting a stash shows its message, date and branch, and one file list with everything the stash holds, the untracked files it saved included. Each file opens its diff against the commit the stash was made on. | 2026-12-06 |
| Work-in-progress row | Drawn only when the repository has uncommitted changes; on a clean repository there is none. It is joined to `HEAD` by a dashed line. | 2026-12-06 |
| Work-in-progress node | A hollow ring: a solid outlined circle with an empty centre, in the lane colour. Replaced on 2026-12-10, see the next row. | 2026-12-06 |
| Work-in-progress node, snake head (first version) | The uncommitted-changes row, and only that row, is marked by the snake head of the logo instead of the ring: the head faces up with its forked tongue out above it, in the colour of the lane it sits on (the lane of `HEAD`), and the dashed link down to the commit leaves its chin and reads as the snake's body. About the size of a commit node. The tongue takes the logo's accent green (`#35d39a`, the theme's accent). Stash rows keep their dashed squares, so the two kinds stay easy to tell apart. The same marker is drawn in the one-column graph beside a diff. The approved mockup (`mockup/Main.dc.html`, `mockup/Diff.dc.html`) still shows the old circle and is not changed. Judged by the maintainer in the running app, no screenshot. Replaced the same day, see the next row: on screen it did not look like the logo (it was small, its green tongue read as a sprout, and the head on a hairline read as a balloon). | 2026-12-10 |
| Work-in-progress node, snake head and tail (rework) | The maintainer judged the first version on screen: "I think it doesn't look too much alike" to the logo. After two sheets of variants (mock-up sheets made for the decision, not kept in the repository) the decisions, verbatim. Tongue colour: "The lane's colour, as in the logo (Recommended)". After sheet 1: "The best tongue is H, the best head is A, but I think the bottom of the head, the part that connects to the body looks weird on that oval finish, instead should have some other shape, maybe much less oval, or maybe convex or not sure, give me more designs preserving the tongue of H and the head size of A." and "Or maybe the head of A, but with a body like in B, but it is not a neck, it is the whole tail, and it goes until the node/circle of the last commit." After sheet 2: head shape "As in J", tail "Banded, tapering (Recommended)" (thick at the head, about 7 points, thin at the commit, about 2 points, in solid segments with small gaps; keeps the "not committed yet" meaning and stays light), priority "Balanced (Recommended)". Built: the head of panel J, a shield with rounded shoulders and a nearly flat bottom as wide as the tail, 12 points wide and 12 high (the outline is the logo's head as quadratic curves, scaled); a forked tongue of 3.3 points above it (stem 1.9, fork 1.4, spread 1.1 each side, stroke 1.0, round caps) in the lane colour; two round eyes of 1.2 points radius in the background colour; the tail in the lane colour from the flat bottom down the lane to the circle of the commit the changes hang from, 7.2 points wide at the head narrowing to 2.2, in solid bands of 8 points with gaps of 3. The same in the one-column graph. Only the uncommitted-changes row gets it; stash rows keep their dashed circles; every other link is untouched. Working choices of the build, not decisions of the maintainer: (1) the tail narrows from 7.2 to 2.2 points over at most 85 points (the length the mock-up showed for a commit three rows down), or over the distance to the edge of the commit's circle when that is shorter, so it is thin where it reaches the circle in every layout (a commit in the next row gets a taper of 17 points); it then keeps 2.2 points, still banded, to the commit; the width and the bands are functions of the distance from the head alone, so every row paints its own piece and the bands meet across rows; (2) a band is a plain rectangle of the width at its start, so the first band is as wide as the flat bottom of the head (the mock-up drew narrowing trapezoids; at the far end of a band the rectangle is wider by 40 / taper points: 0.47 for the full 85-point taper, under a quarter point on each side, and up to 2.35 for the shortest, 17-point taper of a commit in the next row) and each band is one quad; band widths are snapped to whole device pixels of the parity that keeps the band centred on the lane, so at 100% scaling the first band is 8 pixels, not 7.2; (3) when the commit is in another lane the tail goes down the column, then across the commit's row at mid-height with the same square corner the dashed link had, bands and taper continuing along the path, the band at the corner reaching back half its width to fill it; (4) the first band starts at the bottom of the head, about 1.8 points lower than on the sheet; (5) the one-column graph uses the same sizes; (6) while `HEAD`'s commit is not loaded, the snake's column is the widest row loaded so far, and it is worked out again when `HEAD`'s row comes in (it can move while the batches arrive; it is not frozen), but the graph column is not widened for it until `HEAD`'s row is in, so loading does not widen and narrow it; (7) a column that does not fit the graph cell (the user dragged the column narrower, or the lane is beyond the 360 points below) falls back to the last visible lane, where the tail may run along commit lines and behind their circles. The approved mockup still shows the old circle and is not changed. How it looks on macOS and on Windows is judged by the maintainer in the running app. After it was built the maintainer saw a real capture and said: "The design looks good but the mock has an error, the snake comes from a branch that has a yellowish color, so the snake should follow that color, in the mock it is blue." The explanation: the uncommitted changes hang from the checked-out commit, so the snake takes the colour of that commit's lane (`main`, blue); the colour was right and the path was wrong. In a wide history the graph column was capped at 240 points (seven lanes), the snake's lane did not fit, and the tail was drawn on the last visible lane, the yellow branch's, passing behind that branch's circle (the earlier dashed link did the same). Decision: "Fix the path, keep the colour (Recommended)" (2026-12-10). Width decision (2026-12-10): "Grow, up to 360 points (Recommended)" (option text: the graph column grows just enough to show the snake's lane, to at most 360 points, twelve lanes; beyond that the old fallback applies (last visible lane, may overlap), as a documented limit). As built: the automatic graph width is the larger of the history's own width (cap 240) and the width that shows the snake's lane, at most 360; 360 points show eleven lanes fully (columns 0 to 10), so a snake lane at column 11 or further right uses the fallback, and twelve lanes would need 372 points (open for the maintainer). A width the user dragged still wins. What gives way when the graph grows by up to 120 points, as the budget decides: in the wide layout the message column shrinks first, down to its 160 points, and only then is the graph cut back (at a centre of 1000 points the message goes from 258 to 160 and the graph is cut from 360 to 338; the labels and the columns on the right keep theirs); in the compact layout the labels column shrinks first, down to 40 points (at 660 points from 138 to 40, which hides most branch chips), then the graph, to 36 points; the message column never goes below 160 points in either layout. While `HEAD`'s commit is not loaded, the snake's lane does not widen the graph (the width is what it was before: the lanes loaded so far, at most 240, with the snake's column counted among them); once `HEAD`'s row is in, the graph grows to show the exact column once. | 2026-12-10 |
| Stash rows, a lesser snake head (fix round 0.5.1) | Maintainer's decision, 2026-12-12, form "D2" of the mock-up sheet: a stash row's dashed square becomes the uncommitted head's own shape at its full size (12 points high), as an outline only, 2 points wide, in the lane colour; the interior is the same dark colour the square had; the crown is solid from cheek to cheek; the jaw is dashed in three dashes that meet the crown with no gap; the tongue is forked and points up; two eyes in the lane colour; the normal solid lane line leaves from the chin. The uncommitted row keeps its filled head and thick dashed body. As built, the numbers of the mock-up script: the outline's centre line is the head's curves scaled by (12 - stroke) / 12, so the stroke fills the 12 points; the cheek is where the centre line reaches 7 / 12 of the head's height; eyes 2.1 points from the lane and 6.3 below the outer top, radius 1.0; the tongue is the uncommitted head's (stem, fork, spread, stroke 1.04) on the outer top. The curves and the tongue come from the same constants and function as the uncommitted head (`snake.rs`). The head's bottom is on a whole device pixel, centred on the middle of the row; the outline and the tongue are whole device pixels wide (at least one), and the tongue is moved half a pixel when its width and the lane line's width differ in parity, so that it stands on whole pixels. The head is built once per scale and shared by every stash row; a row only moves it. Working choices, not decisions: (1) the mock-up's rule for the number of dashes (5 on, 2 off) gives three dashes of about 3.9 points at scales 1, 1.5 and 2 (the jaw is about 16 points long) and two dashes at 1.25, so the number is fixed at three with 2 points between them, and the dashes come out 3.7 to 3.9 points long, not 5; at 100% scaling a dash is 4 pixels with 2 pixels between; (2) the dashes and the crown have flat ends so that they meet exactly on the cheeks; (3) the one-column graph beside a diff keeps its small dashed square for stashes (its marker is a smaller, separate drawing); (4) the box of the head is about 14 points wide and from the tip of the tongue (about 7.2 points from the top of the row) to the chin. Painting is not observable on the test platform: the paths were not seen on a screen. Follow-up: the outline has six flat pieces per curve (it had four), so no corner between two pieces turns more than 18 degrees (it was about 25, a faint facet of about 0.9 px on a 2x display); a test states the deviation bound and the turn bound. The shape is still built once per scale. To look at: the Mac at 2x and Windows at 100% and 125%: the outline is crisp, three separate dashes are visible, the tongue is not cut by the row above, the lane line leaves the chin without a gap. | 2026-12-12 |
| Stash badge | "Give stash rows a \"STASH\" badge now" (option text: a small badge like the "WIP" one, in front of the stash message, in the fix round after iteration 3). Why: in the commit graph a stash row shows Git's default stash message, for example "WIP on main: latest", right below the uncommitted-changes row that carries the "WIP" badge, so stashes looked like uncommitted work. Working choice, not the maintainer's: the badge is built by the same function as the "WIP" one (same shape, font, size and colours, the theme's chip colour), the message after it still truncates with an ellipsis, and the one-column graph has no message column and is unchanged. The approved mockup is not changed. | 2026-12-10 |
| Right panel, collapsible | The maintainer asked: "Can we make the right panel collapsable with auto-collapse if no node is selected? In the case I saw that would allow the extra width to be visible and perhaps even more text of the commit messages." The decisions, in the words of the chosen options: when, "In this fix round"; collapsed shape, "A thin strip at the right edge"; strip content, "An arrow and a vertical label"; label, "\"Details\" (Recommended)"; manual toggle, "Yes, until the selection changes (Recommended)" (option text: clicking the strip opens the panel even with nothing selected, and a small arrow in the open panel's header closes it even with a commit selected; the manual choice holds until the next change of selection, then the automatic rule applies again); motion, "1. We may put slide in iteration 4 if I observe it being too ugly" (option 1 was: instantly, in one frame; settled on 2026-12-10: not built, see the decisions of iteration 4); clearing a selection, "Escape, and a click on the selected row (Recommended)" (option text: Escape first closes an open diff; pressed again, or with no diff open, it clears the selection and the panel collapses; clicking the already selected row also clears it); freed width, "To the commit message column (Recommended)" (the graph column keeps its own rule). So the panel is open while a commit, a stash or the uncommitted-changes row is selected and collapsed to the strip while nothing is; the app starts collapsed; the panel opens again at its previous width; the strip has the tooltip "Show details". Working choices of the build, not decisions of the maintainer: (1) the strip is 28 points wide, the whole of it clickable, with a left arrow 12 points from its top; (2) the label is written as stacked letters, one under the other, because the pinned GPUI paints text glyphs unrotated (its `svg` element can rotate, but the product has no asset source and the label would have to be drawn as outlines); (3) the arrow in the open panel's header points right, sits at the right end of the 44-point header, says "Hide details", and the commit details and uncommitted headers keep 36 points clear for it on their right; (4) the layout of the commit list (wide or compact) is chosen from the centre width the open panel leaves, so collapsing never switches it: no header comes or goes and the rows stay under the pointer, and the freed width goes to the message column (the labels column grows back to its own width first: at the default 1280-point window, with a wide history, from 138 to 184 points, and the message takes the other 306 of the 352); (5) Escape with nothing selected does nothing, so a panel opened by hand stays open; (6) only the first press of a click clears the selected row, so a double click leaves it selected; found in review, to be put to the maintainer: a double click on the selected row clears it on the first press and selects it again on the second, so the panel collapses and opens again and the commit's details are requested once more; (7) in the one-column graph beside a diff, a click on the selected row closes the diff and keeps the selection, as Escape's first step; (8) while the rows are frozen during a rebuild, Escape and a click on the selected row do nothing, as the arrow keys; (9) a refresh that removes the selected commit selects `HEAD`'s commit (as before), so the panel stays open, and a panel closed by hand opens again; (10) closing the panel by hand does not close an open diff; (11) the welcome screen and the error page show the strip too; (12) after a click on the strip or the arrow the keys go back to the graph (or to an open diff); (13) a jump from the left panel to the commit that is selected already changes no selection, so a panel closed by hand stays closed; (14) when the uncommitted-changes row goes while it is selected, `HEAD`'s commit is selected and the panel stays open (or opens again), and with no `HEAD` row the selection ends and the panel collapses; (15) while the panel is collapsed the reads of the uncommitted state go on, as they feed the graph's uncommitted row; (16) the window hands the graph its centre width every frame, so opening or closing the panel draws the graph once. Choice (4) differs from what the build brief expected (a switch to the wide layout when the panel collapses): with it, at the default 1280-point window the wide layout and its column header no longer appear while the panel is collapsed. Open for the maintainer. | 2026-12-10 |
| Work-in-progress row text | "Uncommitted changes" followed by counts per kind (staged, unstaged, untracked), a zero count left out. The author, date and hash cells stay empty. | 2026-12-06 |
| In-progress notice | During a merge, rebase, cherry-pick or revert, a notice such as "Merge in progress" stands in front of the row text. A notice only. Conflicted files are not marked; they are listed like any other changed file. | 2026-12-06 |
| The three lists | The right panel has three lists, Staged, Unstaged and Untracked. Ignored files are never shown. Each list shows at most 1,000 files, then "and N more". | 2026-12-06 |
| Untracked folders | An untracked folder is one row. It opens and closes with a chevron like the folder rows of the Tree view, and its files are listed only when it is opened. | 2026-12-06 |
| Files that need a filter | A file that needs a program named by the repository's configuration (a clean filter, Git LFS for example) is still listed when Git can tell without the filter. Its diff area says the diff is not available because the file uses a filter. | 2026-12-06 |
| Details of the lists | PROPOSAL: conflicted files appear in the Unstaged list. The counts on the row are exact even when a list is cut at 1,000, and an untracked folder counts as one. The 1,000 limit also applies inside an opened untracked folder. The three lists get the same Path/Tree switch as the commit file list. | 2026-12-06 |
| To verify | TO VERIFY, settled by the first Opus package and reported: whether `git status` itself runs a repository's filters for some files; how older stashes are listed safely, since the safe command builder refuses `stash` and `reflog` today. | 2026-12-06 |
| Manual Refresh | A View > Refresh menu item, Cmd+R on macOS and Ctrl+R and F5 on Windows, and a button in the toolbar. | 2026-12-06 |
| Status bar notes | A folder that cannot be watched: a lasting note, "Automatic refresh is off for this repository. Use Refresh." While the catch-up refresh after a lost watch runs, the note is "Refreshing…" instead (2026-12-10). An automatic refresh that is stopped for not answering leaves a note too (see the architecture decisions). | 2026-12-06 |
| Git not answering | A command the user started: after 30 seconds without output a notice asks "Git is not answering. Keep waiting or stop?", and nothing is stopped without the user's click. PROPOSAL: loading a large history is not cut off while rows keep arriving. | 2026-12-06 |
| Hash column | The cell never wraps, and its default width is set from the real font so that seven characters fit, with a test. (Found by the maintainer on 2026-12-06: at the default width the seventh character wrapped onto a second line.) | 2026-12-06 |
| Empty author | An author with neither name nor email: the cell is left empty, with no placeholder. | 2026-12-06 |
| Column divider cursor | The resize cursor on the column dividers stays untested, under the standing exception for what the test platform cannot observe. | 2026-12-06 |

## Iteration 4: search, finder, command palette, tabs

Decided on 2026-12-10 in the question dialog. Text in quotes is the maintainer's own wording.

| Topic | Decision | Date |
|---|---|---|
| Search in the graph | Typing in "Search commits" keeps the graph whole: matching rows are highlighted, the others dimmed, with a match count and next/previous (Enter, Shift+Enter). The list is not filtered. | 2026-12-10 |
| What search looks in | The first message line, the author and the hash. Not the message body. | 2026-12-10 |
| Search working choices (not asked, not decisions) | Substring match, case-insensitive; the hash matches by prefix; results grow while the history loads. | 2026-12-10 |
| Finder contents | One box offers: open and recent repositories; branches, tags and stashes, where Enter jumps to the item in the graph; changed files, where Enter opens that file's diff ("Also files, opening the diff"); and commands. | 2026-12-10 |
| Commands | What the app can do: open repository, close tab, switch tab, refresh, focus commit search, show or hide the details panel, diff mode unified/split/inline, word diff, ignore whitespace, Path/Tree, copy the selected commit's hash, quit. Plus the mockup's write commands listed greyed out ("Same, plus writes greyed out"). A greyed-out command cannot run. | 2026-12-10 |
| Finder working choices (not asked, not decisions) | The finder's files are the changed files of the selected commit, or of the work in progress; greyed-out commands rank below usable ones. | 2026-12-10 |
| Finder source working choices, package 13 (not asked, not decisions) | Choosing an open repository switches to its tab; a recent one opens in a new tab. A recent that is also open is listed once, as open. Choosing a branch, tag or stash jumps to its commit by the same call as a click in the left panel. Choosing a changed file opens its diff by the same call as a click in the right panel (the caller's own choice, not the maintainer's). The files are those of the list the right panel shows: the selected commit, the selected stash, or the three lists of the work in progress (a folder of untracked files is not listed); with nothing selected there are none, and at most 5,000 are listed. Repositories show their path with the home folder shortened to `~` (on Windows `~` and backslashes, names compared without regard to case); the status bar and other places keep their full path. The finder matches the folder name only, not the path. Descriptions are "Open tab · path", "Recent · path", "Checked-out branch", "Local branch", "Remote branch", "Tag", "Stash", "Detached HEAD", and for files the change ("Modified") or the list ("Staged"); the mockup's "Check out" and "File history and blame" do not say what Enter does here. Commands named by the package author: Search commits, Close tab, Next tab, Previous tab, Diff layout: unified / split / inline, Show changed files as a path list / as a tree, Copy the commit hash, Quit gitMedussa; "Hide details panel" and "Show details panel", "Turn word diff on" and "off", "Ignore whitespace in diffs" and "Stop ignoring whitespace in diffs" change with the state. The diff and file-layout commands work with no repository, because they set choices for the whole app. Pull and Push are listed greyed out beside the mockup's write commands. Greyed-out commands show no key, since the mockup's keys are not bound. Copy the commit hash needs a selected commit. | 2026-12-11 |
| Keys | Cmd on the Mac, Ctrl on Windows. Cmd/Ctrl+P opens the finder with everything in one box. Cmd/Ctrl+Shift+P opens the same box showing commands only. Cmd/Ctrl+F puts the caret in "Search commits". Cmd/Ctrl+1..9 and Ctrl+Tab switch tabs. | 2026-12-10 |
| Tabs | A background tab stays loaded, so switching is instant. Opening a folder that is already open switches to its tab (a subfolder of an open repository counts as the same repository). | 2026-12-10 |
| Saved between launches | The open tabs, the active tab, 10 recent repositories, and the view choices (diff mode, word diff, ignore whitespace, Path/Tree, column widths, panel folding). At launch only the active tab loads; the others show their name and load when first selected. A tab whose folder is gone, or is no longer a Git repository, keeps its tab and shows the existing message page with Close and Choose folder. The file and its format are in the [architecture decisions](../architecture/decisions.md). | 2026-12-10 |
| Saving working choice (not asked, not a decision) | View choices and column widths are saved once for the app, not per repository. | 2026-12-10 |
| Tabs working choices (not asked, not decisions) | A new tab goes after the last. Closing a tab shows its right neighbour, else its left. Ctrl+Tab and Ctrl+Shift+Tab go round; Cmd/Ctrl+1..9 select that tab and Cmd/Ctrl+9 is the ninth, not the last. Cmd/Ctrl+W closes the tab shown. A middle click closes a tab. Many tabs shrink to 100 px, then the strip scrolls sideways (no scroll bar), and the tab shown is scrolled into view. Two tabs with the same folder name are not told apart yet. The tab "x" and Cmd/Ctrl+W on the welcome screen do nothing. Tabs are at most 240 px wide (the single tab was at most 280 px). A folder inside an open repository with a `.git` entry (folder or file) on the way up is another repository and gets its own tab; a bare repository kept inside a work tree has no such entry and goes to the outer tab. A folder with `..` in its path opens a tab of its own. Two tabs found to be one repository once loaded become one: the newer closes, the older is shown. A tab of an unwatched repository is compared once when shown again, as a window return does (not within 90 s of its last refresh). A repository that moved while its tab was in the background opens again when the tab is selected. "Open another folder" on an error page leaves the failed tab open. Git's silence note is cleared on every switch. The right panel follows the selection of the tab shown, so opening or closing it by hand is forgotten on a switch. | 2026-12-11 |
| Saving and restoring working choices (not asked, not decisions) | What is saved of the view choices: the diff view's four choices, Path or Tree of each of the three right-panel contents (two new keys, `uncommitted.layout` and `stash.layout`, written only when `tree`), the graph's column widths, the two side panels' widths (cut to what a drag allows) and the left panel's folds per repository. Not saved: whether the right panel is open (it follows the selection). A folder on the command line is opened and shown in addition to the restored tabs (the tab that has it when there is one). The recent repositories are the repositories opened or shown, most recent first, ten at most, open tabs included; showing a tab moves it to the front; the file keeps the ones that are not open tabs, and a start puts the open tabs in front of them. A settings file written by a newer version is read as far as it is understood and never written over for the whole run (no notice is shown for it yet). A settings file that cannot be read is kept, not replaced (iteration 5, decision 11): one that was read but is not ours is moved aside inside the settings folder as `settings.txt.unreadable-<UTC time>`, the defaults are used, and a notice above the centre names the backup; one that could not be opened is left where it is and nothing is saved in that run, which the notice says. Working choices there: the cap of five backups with the oldest removed, the name and the notice's words. A file with a header and some damaged lines is not moved. Writes follow a change after a pause of 0.4 s (one write for a burst, at most one more after a write in flight), run on the background executor, and the last state is also written at the quit and when the window is closed. The column widths and the folds have no change event: they are written at the next tab event, change of window focus, change of a diff or Path/Tree choice, drag of a panel divider or the quit, so a crash right after changing one can lose it. A benchmark run reads and writes no settings. | 2026-12-11 |
| Right panel slide animation | Not built. "Number 2 is not needed, to me it looks good as it is, and is fast, which is normally a priority in this project." The panel keeps changing in one frame. | 2026-12-10 |

## Fix round after iteration 4 (0.4.1): About, search arrows, saved root

Decided by the maintainer on 2026-12-11.

| Topic | Decision | Date |
|---|---|---|
| About dialog | The application shows its version in an About dialog: a card inside the main window, on the overlay layer the finder uses. It holds the logo, the name gitMedussa, the version line and a link to the GitHub repository. No author. The version line reads "Version 0.4.1 (e7dfba7)": the version and the short commit of the build. | 2026-12-11 |
| Reaching About | From "About gitMedussa" above Quit in the Mac's application menu, and from an "About gitMedussa" finder command on both systems. | 2026-12-11 |
| Reaching About, reason | Note, not a decision: Windows has no menu bar, which is why the finder command exists; the maintainer chose it knowing this. | 2026-12-11 |
| Search arrows | Two arrow buttons inside the search box, at its right end: up for the previous match and down for the next. They show only when there are matches. They do what Shift+Enter and Enter do. The down arrow takes the accent colour while the keyboard is in the box, so it is evident that Enter goes to the next match. No tooltips. | 2026-12-11 |
| Short count | In a narrow window the count reads "2/2" in place of "2 of 2", and "0/2" when no match is selected. | 2026-12-11 |
| Saved root | Once a tab has loaded, the saved tab and the recent-repositories entry hold the repository's root folder, not the folder that was opened. The bug this fixes: a restored tab that was opened from a subfolder showed the subfolder's name until it loaded. | 2026-12-11 |

### About dialog: working choices (not asked, not decisions)

Taken by the author of package 2 of the 0.4.1 round; the maintainer has not decided them.

| Topic | Working choice | Date |
|---|---|---|
| Logo | The approved full mark `docs/design/logo/gitmedussa-mark.svg`, 84 px, painted as 35 paths from a constant table, in its own colours. The parts the SVG fills with the dark ground colour (the eyes of the five snake heads, the almond eyes of the face, the gaps where two snakes cross and the centres of the three nodes) are painted in the card's own colour. Drawing the SVG as an image was tried and rejected: it added 1.8 MB to the release binary; the paths add 16.7 KB. Nothing is decoded or held while the card is closed. | 2026-12-11 |
| Link | The text is `github.com/davidbejar/gitmedussa`; a click opens `https://github.com/davidbejar/gitmedussa` through `cx.open_url`. Pointer cursor, underline on hover, no tooltip. | 2026-12-11 |
| Card | Centred in the window over the finder's dimmed scrim, 320 px wide, with the finder card's radius, border, colours and shadow. The version line is not selectable or copyable. | 2026-12-11 |
| Behind the card | While About is open, Cmd/Ctrl+P, Shift+P, O, W, F and the tab keys do nothing, as with the finder, and the wheel and hover behind it reach nothing. Opening About while the finder is open closes the finder and shows About; opening it twice does not stack two. The keyboard goes back to where it was. | 2026-12-11 |
| Command and key | No key is bound to About and its finder command shows none. The command reads "About gitMedussa", described as "The version of the program and its web page". | 2026-12-11 |
| Menu | The separator between About and Quit in the Mac's application menu follows the Mac convention; the maintainer asked for About above Quit only. | 2026-12-11 |

## Iteration 5: file history and blame

Decided on 2026-12-11 in the question dialog. The approved mockup is
[History.dc.html](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html), built as drawn except where a row below says otherwise.
Only the sentence and the chosen option in the "Where a file's history starts" row are the
maintainer's own words; other quoted text is the names of buttons, rows and menu items. This table
is what was decided. The history screen (package 5) is built against it; what was built, and where
it differs from the mockup, is in the section "The file history screen as built" below. The other
parts (the entries, the menu, the "Uncommitted changes" row, the File view with blame) are other
packages of the iteration and are described when they are built.

| Topic | Decision | Date |
|---|---|---|
| Ways in | All of these: a "History" button in the header of the open diff view; an icon on a changed-file row, shown on the row under the pointer; and a small right-click menu on files with exactly "File history", "File blame" and "Copy file path". "Open file" and "Show in Finder" are not built; the write items stay in their milestones. The finder stays as it is: it keeps opening diffs and does not list tracked files. | 2026-12-11 |
| Where a file's history starts | Asked where the history starts, the maintainer answered: "Can it can be like 1 and 2 at once, meaning, it shows 2 by default but gives the option to show what happened after (if after exists).?" and then chose "Later on the checked-out branch, added above". So the list starts at the commit the user came from and goes back in time, following renames. | 2026-12-11 |
| "Show N later commits" | When the file has later commits between the commit the user came from and the checked-out commit (HEAD), a line "Show N later commits" appears at the top of the list. A click adds them above, newest first, and the commit the user came from stays selected. If that commit is not part of the checked-out branch, no line appears. | 2026-12-11 |
| "Uncommitted changes" row | Included: one row, "Uncommitted changes", at the top, only when the file on disk differs from the checked-out commit. Its Diff view is the file on disk against HEAD, staged and unstaged changes together. Its File view is the file on disk; with blame on, changed lines are marked "Not committed yet". It follows the automatic refresh. | 2026-12-11 |
| "Show in graph" | Clicks select within the history screen, as in the mockup. A "Show in graph" control on the selected commit's strip closes the history and scrolls the graph to that commit, selected. Closing with Esc or the X returns to the graph where it was. | 2026-12-11 |
| Syntax colours | None. They are not in milestone 1. | 2026-12-11 |
| Diff view of the history screen | The product's existing diff view, with its option bar and the app's saved diff choices. | 2026-12-11 |
| Blame switches | Plain blame by default (git's default, the file followed across renames), plus two switches in the header beside "Show blame": "Detect moved lines" (within the file) and "Detect copied lines" (from other files). Both are off at every start and are not saved. Results are shown as they arrive. | 2026-12-11 |
| Which view opens first | The history screen always opens in Diff view, from the button and from the row icon. The menu's "File history" opens Diff view; the menu's "File blame" opens File view with blame on. None of this is saved. | 2026-12-11 |
| Large files | The File view uses the diff view's size limit and its "Load anyway" notice, and the same refusal for binary files. Blame starts only after the file is shown and can be stopped. Closing the screen or selecting another commit stops the git run. | 2026-12-11 |
| Windows title bar | The native bar is forced dark with a Windows call and its colour is set to match the app. It is not a self-drawn title bar. | 2026-12-11 |
| Finder paths | The finder shortens the home folder to `~` in repository paths, and the Windows equivalent. | 2026-12-11 |
| Text box caret | The caret of an empty focused text box is drawn before the placeholder text, not on top of its first letter. | 2026-12-11 |

The settings file that cannot be read, and the two leftovers that are not in this iteration
(recents counting the open tabs, and the third window buffer), are in the
[architecture decisions](../architecture/decisions.md#decisions-of-2026-12-11-interview-for-iteration-5-file-history-and-blame)
and the [roadmap](../roadmap.md#iteration-5-file-history-and-blame).

### The file history screen as built (iteration 5, package 5)

What was built against the table above, and how the screen differs from the
[mockup](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html). Only the first list below is decided; the working choices were
made by the package's author while building, none of them was asked of the maintainer, and each can
be changed.

**Built as decided** (each point is in the table above):

- The screen takes the place of the graph, with a header and a close button, a list of commits on
  the left and the diff of the selected commit on the right, as in the mockup. Escape and the X
  close it and the graph is as it was.
- The list starts at the commit the user came from and goes back in time, newest first, following
  renames.
- "Show N later commits" is the first item of the list when the file has later commits between the
  start and the checked-out commit. A click adds them above, newest first, and the start stays
  selected. No line appears when the start is not part of the checked-out branch.
- The right side is the product's diff view with the window's saved diff choices, the size limit
  and "Load anyway", the refusal for binary files and "Ignore whitespace" (and "Compute MD5", which
  the diff view has). A strip above it names the commit and has "Show in graph".
- "Show in graph" closes the history and selects the commit in the graph.

**Working choices of the package's author** (not asked; each can be changed):

- A history is kept per tab and is not saved.
- Following renames goes on through copies too: a copy is followed to its source and its diff is
  against the source.
- The commit the user came from is selected; when it is not one of the rows (a merge that took the
  file unchanged), the first row is selected. A merge is a row when the file differs from its
  first parent, and its diff is against the first parent.
- No "Show N later commits" line appears when `HEAD` is the start, when `HEAD` names no commit
  (an unborn branch), or when the later run fails. `HEAD` is read once, when the screen opens,
  from the graph's refs; when they are not known yet, the later commits are looked for once, when
  they arrive.
- The line is not offered before the earlier run has delivered a row or has ended, so that it
  never stands alone over an empty list. A click on it selects the first row when nothing was
  selected. The list does not move when the line appears.
- The keyboard: up and down move the selection by one commit, page up and page down by a screen,
  home and end to the first and the last. They act only when the list has the keyboard; with the
  File view focused they are left to it. Leaving the toolbar's search box, the left panel's filter
  or the finder gives the keyboard back to the history, so Escape still closes it.
- A diff that the page is asked to show closes the history. "Show in graph" clears the diff that
  was under the history.
- The strip above the diff (short id, subject, author and day) is the author's design; the mockup
  has a similar strip.
- The extra row at the top ("Uncommitted changes" for package 4), the Diff / File switch and the
  header's room for the blame switches (package 6) are seams: nothing is shown until their owners
  register them.
- Every row is kept in memory, about 158 bytes for a realistic row (a path that repeats is kept
  once). That is 15.8 MB for 100,000 rows, counting the rows' chunks only: the model's other
  structures, the text cache and the screen's own memory are not in the figure.

**Differences from the mockup.** Found by reading the mockup's markup against the code; no
screenshot was compared, because capturing the screen needs the maintainer's permission each time.

| Mockup | Built | Why |
|---|---|---|
| A 36 px line "Renamed from src/net/socket.ts" after the last row where the name changes | The second line of the row says "Renamed from" or "Copied from" and the old path; and a banner "This commit renamed A to B" sits under the strip for the selected row | The list is a uniform list of one row height, which cannot hold a line of another height. The banner is the mockup's own for the selected commit |
| The strip shows "+added" and "-removed" counts, and in the File view a line label | The strip has the short id, the subject, the author and the day, and "Show in graph" | The strip is built from the row alone when the selection moves; the counts are known only when the diff has been read. Not built |
| One header over the right side | Two headers stacked: the strip, and the diff view's own file header (path, status, the option bar) | The diff view is the product's and has its own header. The strip carries the commit, the diff header carries the file |
| The close button is a drawn cross | The close button is the text character U+2715 | Not worth an icon of its own yet; the same size and place |
| The footers ("Loading older commits", "End of history") are about 36 px high | Each is one list item of the row height (54 px), with 16 px of room below the text | The list is uniform. They scroll with the list and the End key brings them into view |
| No "Show N later commits" line, no extra row | Both exist | They are decisions of 2026-12-11 that the mockup does not draw |
| The header is a grid of three columns | The header is a row with the title and the actions as two equal halves, the switch between | The same look; the layout is simpler in GPUI |

The clock icon of the header, the rename icon of the banner and the footers inside the scrolled list
were differences too, and were built as drawn.

**Open question for the maintainer** (not decided): typing in the toolbar's search box while the
history is open filters the graph underneath, which is hidden, so nothing shows the result. Should
focusing the search close the history, so that the graph and its matches are seen? Until it is
answered, the search box works as before and Escape in it gives the keyboard back to the history.

### The File view and the blame as built (iteration 5, package 6)

What was built against the table "Iteration 5: file history and blame", and how it differs from the
[mockup](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html). The decisions are the maintainer's, from 2026-12-11; everything
under "Working choices" and "Differences from the mockup" is the package author's own choice. None
of it was asked of the maintainer, and each point can be changed. Found by reading the mockup's
markup against the code; no screenshot was taken or compared, because capturing the screen needs
the maintainer's permission each time.

**What it is.** The right side of the history screen has a Diff / File switch. The File side shows
the whole file at the selected commit as lines (monospace, line numbers, no colours, scrolling both
ways), or the file on disk when the "Uncommitted changes" row is selected. "Show blame" in the
header adds a gutter on the left with, at the first line of each run of one commit, the author's
initials, the author, the age, the short id and a colour band at the edge. A click on an entry
selects that commit in the list when it is one of the rows. A strip above the lines, while blame is
on, has the two switches and the progress of the run.

**The decisions, as met.**

| Decision | How it is met |
|---|---|
| 3. Uncommitted changes are included | The extra row's File view is the file on disk and is blamed with the work tree as its source; lines that are in no commit say "Not committed yet". It follows the automatic refresh: when the status was read again, the file is read again, and nothing happens if the bytes are the same |
| 5. No syntax colours | The text is one colour |
| 7. Plain blame by default, two switches off at every start and not saved, results as they arrive | Blame is Git's default (the file followed across renames). "Detect moved lines" and "Detect copied lines" are off at every open, and nothing is written to the settings file. A change of a switch clears the gutter and the new run's results show as they arrive (see "Working choices" for the alternative) |
| 8. Nothing is saved, the screen opens in Diff view | The File view saves nothing: not the side, not blame, not the switches. "Show blame" is off when the screen opens (package 8 will turn it on for "File blame") |
| 9. Large files, binary files, blame after the file is shown, stop on close and on another commit | The size limit and the "Load anyway" notice are the diff view's; a binary file is refused as in the diff view. Blame starts only after the frame that shows the text was presented. Closing the screen, selecting another row, showing the Diff side, turning blame off and the Stop button each kill the `git` run (tested with a stand-in `git` that hangs) |

**Working choices of the package's author** (not asked; each can be changed):

- A row that deleted the file says "File deleted" and reads nothing. A symlink shows a notice with
  its target and no lines or blame. An empty file has a notice. A read that failed has a panel with
  the reason. Every other state of the file (binary, too large, absent, a folder, a submodule, not
  in this clone, no work tree, a filter or an encoding Git applies, not on disk, not in HEAD) has its
  own plain panel; the words are in `history/file_view/words.rs`.
- A new blame run waits 200 ms after a selection and 1 s after the automatic refresh, so that moving
  down the list or a burst of saves starts one run. A switch or "Show blame" starts at once once the
  text is shown.
- When the text changes (another row, or a refresh that finds other bytes) the gutter is cleared and
  the run starts again from nothing: old attributions never stand beside a new text.
- A change of a switch clears the gutter and shows the new run's results as they arrive. The text
  does not move and the gutter keeps its width. Only one blame model is held at a time. **The
  alternative, for the maintainer to choose:** keep the old gutter on screen until the new run is
  complete, then swap. It never shows two results mixed and never flashes, but it stays frozen for
  as long as the run takes (13.7 s with "Detect copied lines" on the measured file), and if the new run
  is stopped or fails the old gutter stands beside switches that say otherwise. The first version
  of the package was built that way; the review changed it to the words of decision 7.
- Showing the Diff side stops the run and lets the text and the blame go; showing the File side again
  reads and blames from scratch. A run that the user stopped is not resumed; "Show blame" off and on
  again starts a new one.
- A blame run that ends without covering every line is shown as failed ("The file may have
  changed"); for the file on disk the text is also read again.
- The gutter entry is shown once, at the first line of a run, as in the mockup. A long run whose
  first line is scrolled out of view therefore shows no attribution on screen. The entry is not
  pinned.
- The tooltip and the click belong to every line of a run, not only to its entry. The tooltip is the
  message, the author and the long date, the short id, and "From <name>" when the file had another
  name in that commit. It is built when it is shown. A click on a commit that is not a row of the
  list (the list holds only the commits that changed this file, and the blame can name another)
  does nothing.
- Colour: the band colour and the background of a run (one of two) are chosen by the commit's id,
  not by the run's number or the graph lane. A commit then has the same colours while results arrive
  and in every file. Two neighbouring commits can share a colour, so a 1 px line in the border
  colour marks the first line of every run except line 1.
- The code font is the app's monospace (Menlo, Consolas on Windows) at 12.5 px, the numbers 11.5 px,
  not the mockup's JetBrains Mono.
- Keys: when the File side is shown it takes the keyboard, so up, down, page up, page down, home and
  end scroll the text at once. Escape still closes the screen. A click on a row of the list gives
  the keyboard back to the list, whose keys then move the selection.
- A line of more than 4,096 bytes shows its first 4,096 and "... N more bytes not shown"; the width
  for the horizontal scroll counts the marker.
- Showing the File side of a screen opened in the Diff view reads the text then, not at open.
- "Show blame" is enabled on the Diff side too (changed on the maintainer's report of 2026-12-12: the
  first build followed the mockup and drew it dimmed there, which looked like a dead control). There
  it is drawn unchecked, whatever the state of blame, and a click shows the File side with blame on
  (the text is read, then blame starts as usual; the two switches stay off). On the File side it
  toggles blame as before. The box and the label are one hit area, as in the diff view's options.
  This is a working choice of the package author, not a decision of the maintainer.

**Differences from the mockup.**

| Mockup | Built | Why |
|---|---|---|
| Only "Show blame" in the header | "Show blame" in the header; "Detect moved lines", "Detect copied lines", the progress sign and "Stop" in a strip of 34 px above the lines, shown while blame is on | The switches of decision 7 do not fit beside the Diff / File switch in the centre column: in the test window they overlapped it |
| (not drawn) | With "Detect copied lines" on, "Detect moved lines" is shown checked and cannot be changed | Git's copied detection includes moved detection; the two runs are the same |
| Run background alternates by the run's number; band colour by the lane | By the commit's id | The run's number changes while results arrive, which would make colours flicker |
| Runs are separated only by their background | Plus a 1 px border line above the first line of each run (not line 1) | Two neighbouring runs can have the same band and background |
| (not drawn) | Lines that are in no commit: the entry says "Not committed yet" in the muted colour, with a muted band and no avatar | Decision 3 asks for the words; the look is the author's |
| Syntax colours | None | Decision 5 |
| One mock file | A panel for each state that is not text | Not drawn |
| The gutter is a sticky column of a scrolling page | The gutter and the numbers stay in place while the text scrolls sideways; each frame builds only the lines in view | Only the visible lines can be built for a file of tens of thousands of lines |
| The hovered line | The whole run under the pointer gets a lighter background | The author's addition, as the mockup has a hover colour but no rule for it |

**Open points for the maintainer** (not decided):

- The strip's place (above the lines, instead of in the header).
- The notice for a Deleted row, and a symlink shown as a notice.
- Whether the gutter entry should stay pinned at the top of a long run.
- Colours chosen by commit id rather than by lane or run.
- Whether a change of a switch should keep the old gutter until the new run is complete (above).

**Not seen.** No screenshot, no look at the real window, no benchmark on a real repository. The
widths and colours were not looked at by eye.
(Added 2026-12-12: the File side with the blame gutter was first seen in a README screenshot taken
after the iteration; see the open points of the [iteration 5 outcome](../roadmap.md#iteration-5-outcome).)

### The "Uncommitted changes" row as built (iteration 5, package 4)

What was built against the decision "Uncommitted changes row" above. The working choices were made
by the package's author; none was asked of the maintainer.

- **The row.** One first row, "Uncommitted changes", above the "Show N later commits" line and the
  commits (it is the newest state of the file, so it is first). It is there when the file under
  the name the history was opened with differs from `HEAD`: a staged edit, an unstaged edit, both
  (one row, one diff of both together), a deletion on disk, a file staged for deletion, a conflict
  (against `HEAD`). It is not there for a clean file, for an untracked name with nothing at
  `HEAD`, or for a file that was renamed after the start commit (names are not followed
  forward). A rename that is staged and not committed yet has a row under the old name, and
  the row says what happened: its strip reads "Renamed to <new path>", and its diff is `HEAD`'s
  file under the old name against the file on disk under the new one (so a pure rename shows
  that nothing differs, and a rename with an edit shows the edit). The History button and the
  row icon open the history of such a file under the old name, the name at `HEAD`, so this is
  where users land. If the new name is then gone from the disk, the row is a deletion again.
- **Whatever the start commit.** The row does not depend on where the history started or on
  whether the start is on the checked-out branch: it is about the file at `HEAD` and on disk. This
  differs from "Show N later commits", which appears only on the checked-out branch.
- **Its diff.** The product's diff view with its option bar: "Ignore whitespace", the size limit
  with "Load anyway", and the refusal of binary files work as for a working file in the graph. The
  old side is `HEAD`'s file, the new side is the file on disk. A file that uses a filter driver or
  a `working-tree-encoding` shows the same quiet line as in the graph.
- **The strip.** The row has its own strip: "Uncommitted changes", the words "The file on disk
  against HEAD", and "Show in graph". That button closes the history and selects the graph's
  uncommitted-changes row, scrolled into view. The button is always drawn on this strip: the graph
  has its row whenever this row exists, because both come from the same state.
- **The automatic refresh.** When the work tree changes while the history is open, the row appears
  or goes, or its diff is read again, without moving the list, the selection or the scroll
  position. If the row goes while it is selected, the first commit row is selected. A refresh
  that finds nothing new leaves the diff view as it is.
- **Known limits.**
  - A file that is staged and then edited back to `HEAD`'s content still has a row, because the
    status does differ, and its diff says that nothing differs.
  - The same holds for a file taken out of the index with `git rm --cached` and left on disk with
    the content `HEAD` has: the status lists a deletion and an untracked file, the row is kept,
    and its diff says that nothing differs.
  - A file whose only change a clean filter hides (the filter rewrites the edit away, so the
    status does not list the file as changed) has no row. A file that the status does list and
    that uses a filter has a row, and its diff says that the file uses a filter.
  - A file past the first 1,000 entries of the staged or the unstaged list (the panel keeps no
    more) has no row.
  - Once package 6's File side is shown, the row's diff is still read in the background while
    the File side is on screen. It is a small cost (one read of one file on each refresh while
    the row is selected), and it is accepted.

### The right-click menu on a file as built (iteration 5, package 8)

What was built against the "Ways in" and "Which view opens first" rows above and the mockup
[Menus.dc.html](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Menus.dc.html). The first part is decided; the second part is the working
choices of the package's author, none of which was asked of the maintainer, and each can be changed.

**Decided** (the table above, maintainer's decision of 2026-12-11):

- A right-click on a changed file opens a small menu with exactly three items, in this order:
  "File history", "File blame" and "Copy file path". There are no other items.
- "File history" opens the file's history in Diff view, from the commit the row belongs to, with
  blame off. "File blame" opens it in File view with "Show blame" switched on: the text is shown
  first, then the blame is read, with "Detect moved lines" and "Detect copied lines" off. Neither
  is saved: a screen opened later with "File history", the History button or the row icon starts
  on Diff view with blame off.
- "Copy file path" puts the path on the clipboard.

**Where the menu opens.**

- On the files of a commit, in the details panel on the right.
- On the files of a stash, in the same panel.
- On the rows of the uncommitted-changes lists (staged, unstaged and untracked), in the Path and in
  the Tree layout. Folder rows and the "N more" rows have no menu.
- It also opens while a file history is on screen, because the right panel stays on screen and
  usable. A choice then replaces the open history, as a left click on those rows does.
- It opens at the pointer and flips to the other side of the pointer at the right and bottom edges
  of the window. The row it is about is marked while it is open; the selection and the open diff
  do not change.
- It closes on Escape, on a click outside it, on the wheel, on choosing an item, and when the window
  loses the keyboard. Up and down move over the items that can be chosen, and Enter chooses. A
  right-click on another row moves the menu there. There is one menu at a time, and it belongs to
  the tab.

**The rule for the uncommitted rows** (a working file has no commit of its own):

- History and blame start at the commit `HEAD` names, and ask under the name `HEAD` knows the file
  by. It is the one rule of the History button and the row icon (`history_path`).
- Both items are off when `HEAD` does not have the file: an untracked file, a file new to the index
  (also when it was edited afterwards: "AM"), and a conflict where our side lacks it. They are also
  off before the first commit.
- A renamed file asks under its old name, also when it was edited after the rename ("RM", whose
  unstaged row takes the name from its staged twin). Blame is also off for a submodule.
- "Copy file path" always copies the path the row has now (the new name of a rename), whatever the
  other two items do.

**Working choices of the package's author** (not asked, not decisions):

- Conflicts: "added by us" (AU), "both added" (AA) and "deleted by them" (UD) have the file at
  `HEAD`, so the items are on. "Deleted by us" (DU), "added by them" (UA) and "both deleted" (DD)
  do not, so the items are off.
- A staged copy asks the history of the file it was copied from, as a rename asks the old name.
- A file of a commit: history is always on. Blame is off for a file the commit deleted and for a
  submodule.
- A file of a stash: history and blame are off, because a stash file has no history of its own.
  Only "Copy file path" works.
- "Copy file path" copies the path relative to the top of the work tree, with forward slashes, as
  Git shows it, and for a rename the new path. A name that is not valid text (not UTF-8) cannot be
  copied faithfully, so that item is off. A name with quotes, spaces or letters outside ASCII is
  copied as it is, not quoted as Git would quote it.
- An item that cannot work is shown dim, cannot be highlighted or chosen, and the keys skip it.
  Nothing is highlighted when the menu opens. The pointer highlights the item under it.
- A separator line sits between "File blame" and "Copy file path", as in the mockup. The keys and
  the pointer pass over it.
- Differences from the mockup: no icons on the items, and no "⌥⌘C" hint on "Copy file path",
  because no such shortcut exists. The text inset is the mockup's without the icon column.
- There is no keyboard way to open the menu. The mouse opens it. Ctrl-click on a Mac opens it too,
  because the toolkit turns it into a right press (read in its source, not tried).
- The menu closes when the tab is switched or closed, and when the page is loaded again. It is not
  kept for when the user comes back. Opening the finder or the About dialog closes it.
- The row the menu is about is shown as the mockup shows a menu's target row: the accent colour at
  0.14 as a fill, inside a 1 px ring of the accent at 0.7.
- A left or middle click outside the menu only closes it (it does not also press what is under
  it). A right click outside closes it and opens the menu on the row under the pointer.
- The look of the menu itself (colours, shadow, radius, sizes) is built from the mockup and has not
  been looked at on a screen.

### File blame from a changed file, and the search box over the history, as built (fix round 0.5.1, package 8a)

Decided by the maintainer (2026-12-12, fix round 0.5.1, decisions 9a and 9d):

- "File blame" on a file of the uncommitted changes panel opens the file history with the
  "Uncommitted changes" row selected, on the File side, with blame on. The file on disk shows with
  its "Not committed yet" lines.
- Focusing the toolbar's search box while a file history is open closes the history first, as
  Escape does. The search then works on the graph that comes back.

As built:

- The menu's "File blame" for a work tree file calls `MainView::open_file_blame_uncommitted`. For a
  commit's file it still calls `open_file_blame`, which selects that commit. "File history" from an
  uncommitted file is not changed: HEAD's commit stays selected on the Diff side, with the
  "Uncommitted changes" row above it. Items that the one `history_path` rule turns off stay off.
- The screen is opened with `HistoryEnv::uncommitted_first`. The first selection is then held
  back in the list model until the owner of the row has the answer. The owner answers from the
  status the panel holds (`HistoryView::uncommitted_answered`): the row is selected if the file
  differs, else the first commit is selected as before. So HEAD's commit is never selected first,
  and no text read, blame run or diff of it starts. The tests count what the hands of the history
  and of the File view are asked: none for HEAD before the answer.
- Working choices, not decisions of the maintainer: (1) while the panel has no state yet (its
  first read has not been applied), the list waits, with nothing selected; (2) if the earlier run
  ends and the answer never came, HEAD's commit is selected, so the screen is never left with no
  selection; (3) a window with no work-tree port answers "no row" at once.
- The search box closes the history from two places: the search shortcut and command, and a frame
  that finds the box has the keyboard when the last frame did not (a click). A history opened while
  the box has the keyboard is left open, because it takes the keyboard on open. The history's
  runs are stopped by the existing rule. The finder (Cmd+P / Ctrl+P) is not changed: it opens over
  the history and the history stays open behind it. Its command "Search commits" sends the same
  `FocusSearch` action as the shortcut, so it closes the history as well (not tried by hand).
- Not seen by eye: both changes were tested headless only.

## Fix round 0.5.1: decisions of 2026-12-12

Decided by the maintainer in a question dialog on 2026-12-12. Each row is a decision.

| Topic | Decision | Date |
|---|---|---|
| Version | This round is 0.5.1, in the workspace `Cargo.toml` only. It is released later, on the maintainer's word. No subagent tags or releases anything. | 2026-12-12 |
| Show blame | "Show blame" works from the Diff side of the file history. One click on the box or on the label switches to the File side with blame on. | 2026-12-12 |
| Dividers | The edge of the right details panel is draggable, as the left panel's is. In the file history, the edge between the commit list and the Diff / File view is draggable. In the File view, the edge between the blame gutter and the code is draggable. In the graph there are three edges: after the branch labels, after the lanes, and the date column. | 2026-12-12 |
| Limits | Each divider has a minimum and a maximum. A double-click puts it back to its default. When the window is narrower than the saved widths allow, the panels shrink to fit and the saved widths are not overwritten. | 2026-12-12 |
| Saved state | Sizes and collapsed states are saved in the settings file, one set for all tabs, and kept across restarts. | 2026-12-12 |
| Collapsing | A collapsed side panel leaves a thin vertical strip with its name, as the right panel does today ("Details"). The left panel becomes collapsible the same way; its strip says "Branches". The arrow on the strip is replaced by our own drawing of a window with a side bar: near the left edge for the left panel, near the right edge for the right panel. It is not a copy of another product's artwork. | 2026-12-12 |
| Shortcuts | Cmd+B (macOS) or Ctrl+B (Windows) toggles the left panel. Cmd+Alt+B or Ctrl+Alt+B toggles the right panel. Both are checked against the shortcuts the product already uses, and both are commands in the finder's command list. | 2026-12-12 |
| Stash rows | A stash row gets a lesser snake head, "D2": the uncommitted head's own shape at full size (12 pt), in outline only (2 pt), dark inside, with a solid crown, a dashed jaw (about 5 pt on, 2 pt off, three dashes), a forked tongue and two eyes in the lane colour, on the normal solid lane line. The uncommitted row keeps its filled head and thick dashed body. | 2026-12-12 |
| Open points taken | (a) "File blame" from an uncommitted file's row opens the history with the "Uncommitted changes" row selected, the File side, and blame on. (b) In the blame gutter, the block's author, age and hash stay shown at the top when its first line is scrolled off. (c) The "Uncommitted changes" row looks like a real row, with a marker and a detail line. (d) Focusing the toolbar's search box while a file history is open closes the history. | 2026-12-12 |

### The pinned blame entry and the Uncommitted changes row as a real row (fix round 0.5.1, package 8b)

Decisions 9b and 9c of the maintainer (2026-12-12). Everything below that is not said to be
decided is a working choice of the package's author.

- **Pinned entry (decided: the entry stays at the top).** With blame on, when the first line of a
  run is above the top edge of the body and the run still covers the line at the top, the run's
  entry (author, age, short hash, avatar, band, background) is drawn at the top of the gutter. It
  is the normal entry's element, with the same tooltip and the same click (it selects that commit
  when it is a row of the list). Its first line must be cut by the top edge, not only gone: at the
  moment a run's first line is exactly at the top its own entry shows and nothing is pinned.
- **Push-out (working choice: exact push-out built).** The next run pushes the entry up as it
  comes within one line of the top, so the entry slides out as in a sticky header. The last run is
  pushed out by the end of the file in the same way. The arithmetic is `file_view/pin.rs`: pure,
  one lookup of the run of the top line (the blame model's search among its runs), no allocation,
  no walk over the file. The rows built per frame are the same as before.
- **No pinned entry** for a top line blame has not reached (it appears when its result arrives,
  without a scroll), with blame off, on the Diff side, and where a notice replaces the text. A
  "Not committed yet" run pins too.
- **Looks (not seen on a screen).** The pinned entry has a 1 px line under it, in the border colour,
  so that it reads as laid over the lines. The line numbers and the code are not covered, only the
  gutter. The hot run under the pointer follows the pointer's line, so while the pointer is over
  the pinned entry the highlight may be on the run of the line behind it.
- **Follow-up: the pin takes the mouse.** It blocks the mouse behind it except the wheel
  (`block_mouse_except_scroll`), so one click is one action and one hover builds one tooltip; the
  wheel over it still scrolls the body. As built, the pin looks like a block's first line (entry
  shown) and draws no boundary mark above it, since it sits at the very top of the body (the painted
  pin says `boundary: false`, and a test pins it for a block that does not start the file).
- **Gutter width.** The pin takes the gutter's width from the same place as the rows (`GUTTER_W`
  through the frame's `gutter_w`), so a later change of how that width is set reaches it.
- **The Uncommitted changes row (decided: a real row).** It has the height and columns of a commit
  row: a marker where the avatar is, the title "Uncommitted changes" in the title's style, a
  second line in the detail style, and no hash. Selection, hover, click and keys are unchanged.
- **The marker (working choice).** A dashed circle of the avatar's size (28 px), 2 px dashed
  border and the word "WIP" in bold monospace (8.5 px), both in the accent colour: the graph row's
  "WIP" tag in the shape of the avatar. The snake head is not drawn here.
- **The detail line (working choice).** "On disk · not committed" as one fixed text. The
  history screen is given only the row's label and note by its owner, and holds no counts of staged
  or unstaged lines, so nothing more is said and no `git` run is started for it. The counts could
  be added later by the window (`main_window`), which has them.

## Fix round 0.5.1 (package 3): the shared divider, as built

What the maintainer decided on 2026-12-12 (question dialog): the side panels, the list of commits
in the file history, the blame gutter and the graph's columns get dividers that can be dragged;
each has a minimum, a maximum and a default; a double-click on a divider puts it back to its
default; a window narrower than the saved sizes allow shows the panels narrower and does not
overwrite the saved sizes; the sizes and the collapsed panels are saved in the settings file, one
set for all tabs, and kept across restarts. This package builds the part they share and converts
the one divider that existed in the way it is told here: the left panel's edge.

**Decided by the maintainer.**

- Dragging, minimum and maximum, the double-click that puts a divider back to its default, shrinking
  to fit without overwriting, one saved set for all tabs.

**Working choices of the package's author** (none was asked, each can be changed).

- The hit area is 6 points wide, inside the pane along its inner edge, so it never lies on the
  flexible part (the left edge's width and place since iteration 1). The cursor is the column
  resize cursor, and it stays so while dragging.
- The edge is tinted on hover as before, and now also while it is held, because the toolkit takes
  the hover look off during a drag.
- The edge follows the pointer: the size is the distance of the pointer from the pane's outer
  edge, not a sum of movements, so a drag that ends at the limit and comes back does not drift.
  At a scale factor of 1.25, 1.5 or 1.75 the boxes lie on whole device pixels, so the edge can be
  one device pixel off the pointer.
- A drag never takes the room of the flexible part: the pane may grow only up to what the row
  leaves after the flexible part's minimum and what the other panes are set to (their wanted
  sizes, as the left edge always did). In a window too short for that the minimum wins, so in a
  window narrower than 980 points with the right panel open the left panel can only be dragged
  to its minimum. The alternatives, not chosen: use the widths the other panes show now (the left
  panel could then take room the window has already taken from the right panel, but could not
  go back, because the right panel grows back as the left one shrinks), or use the other panes'
  minimums (a drag would squeeze them).
- When the row is too short, the right panel gives way first (as before), then the left panel,
  each down to its minimum. A strip (a collapsed panel) never gives way. For a chain of columns
  the author suggests that the one farthest from the flexible part gives way last.
- A saved size over the maximum is drawn at the maximum and stays in the file as it was until the
  user drags; a size that is the default is saved as nothing.
- A double-click is the second press and release of the system's own click count (two). It does
  nothing else: a single click on a divider changes nothing and saves nothing.
- The left panel keeps its numbers: default 240, minimum 180, maximum 480 points. The right
  panel's numbers are unchanged too (380, 280, 640), and the centre keeps at least 360 points.
- Proposals for the dividers still to be built, as starting points for their authors and not
  decisions: history list default 304 (its width today), minimum 220, maximum 560; blame gutter
  default 216 (its width today), minimum 140, maximum 400; graph labels default 184, minimum 40,
  maximum 420; graph lanes minimum 72, maximum 720, with no saved default (the graph chooses it
  from the history); graph date default 104, minimum 56, maximum 240. The graph keeps saving its
  column widths under `columns.*` (a saved size has one key, and a divider that exists in 0.5.0
  keeps its 0.5.0 key); the graph package wires that save to the shared divider.
- Not done here: the right panel's edge and its collapse, the left panel's collapse, the strips
  and their glyph, the shortcuts, the dividers of the history and the graph.

## Fix round 0.5.1 (package 6): the graph's column edges, as built

What the maintainer asked (2026-12-12): draggable edges in the graph, after the branch labels,
after the lanes and at the date column, found in a window that did not seem to have them. They
exist since 0.5.0 (five edges in the wide layout, three in the compact one), but the strips were
invisible and the hover shade was very faint, and the default window is the compact layout, which
has no header. The decisions of the round that apply (dividers findable, a double-click puts a
divider back, limits, one saved set) are the maintainer's. Everything below is the author's working
choice unless it says otherwise.

**The edges.** Wide layout: labels|graph, graph|message, message|author, author|date, date|sha.
Compact layout: labels|graph, graph|message, message|date (the single date column, saved as
`columns.meta`). The one-column graph beside an open diff has no columns and is unchanged.

**Built.**

- Findable. Under the pointer an edge shows a line 2 points wide in the middle of its 6 point
  strip, over the full height of the graph view, in the accent colour at 60 % opacity; while it is
  dragged the line is the accent colour at full opacity. At rest nothing is drawn. The old faint
  shade is gone. The colours, the 2 point line and the 6 point strip are the shared divider's
  (`hover_line()`, `held_line()`, `LINE_WIDTH`, `HANDLE_WIDTH` of `shell/divider/handle.rs`, used by
  `graph/view/edges.rs`), so there is one source for the look.
- Cost per frame. The graph is the hot path, so the edges add almost nothing to a frame: a strip
  is a bare element (cursor, mouse block, drag start), and one canvas laid over the view, for all
  the strips, puts a hitbox on each strip, paints the line of the edge under the pointer, and
  registers three window listeners for the whole view (a mouse move that asks for a frame when the
  pointer enters or leaves an edge, the press, which notes which strip it was on, and the release,
  which ends a drag and handles the double-click). Counted with a counting allocator for one redraw of the full window
  (`tests/graph_alloc.rs`): before the edges had a line, 2641 allocations wide and 1965 compact;
  with a child element and three listeners on each strip, 2697 and 1999; now 2643 and 1968, and the
  test holds both to 5 over the first figures. After the side panels were merged the same redraw
  without the edges' line is 2713 and 2036 (the panels' strips and controls), with the edges 2715 and 2039;
  the bounds follow the new base. Only the held edge and the edge last painted as hovered are fields of the view.
- Double-click. A double-click (a click count of two) on an edge puts back the columns that edge
  moves: labels|graph resets the labels (184) and the lanes; graph|message the lanes;
  message|author the author column (132); message|date in the compact layout the date column
  (108); author|date both (132, 104); date|sha both (104, 68). The lanes column goes back to
  being chosen from the history, not to a width. A single click, or two single clicks, change
  nothing, and a second press that goes on to drag is a drag, not a reset, and a double-click resets only when its press and its release are on the same strip. Reading, not a decision: "that column" was read as "the columns the edge moves", so
  that the SHA column can be put back too. The alternative is the column to the left of the edge
  only.
- Saved. The drag changes the widths as the pointer moves and asks for no save. The release (over
  the strip or anywhere) sends one `ColumnsSettled`, and a reset sends one; the window saves on it
  through its usual path (a pause, then one write off the main thread; the quit writes the last
  state at once). A width equal to its default is saved as nothing (the lanes have no fixed
  default and are kept as dragged). A drag that changes nothing saves nothing.
- Kept from 0.5.0: the limits of every column and the message column's 160 point minimum; the
  wide and compact layouts keep their own widths (`columns.date` and `columns.meta` apart); a click
  on a strip selects no row; the wheel over a strip scrolls the graph; a drag goes on outside the
  strip and the window and ends on release anywhere.
- Storage. The graph keeps its own column code and its `columns.*` keys, not the shared `Sizes`
  and no `layout.*` key.

Two things follow in the record of the saving: the graph's column widths now have a change event
(the one above), so the sentence in the iteration 4 saving row that the column widths "have no
change event" no longer holds for them (it still holds for the folds). A drag that ends where it
began saves nothing, also on the lanes edges: the lanes column stays automatic then. In a centre
too short for the columns, a drag fixes the neighbours that are squeezed at the width they have
(code of 0.5.0); that now reaches the file at the release. Reported, not changed.

**Not changed, and open for the maintainer.** The compact layout, which is the default window, has
no header, so the edges there are findable only by the hover line. Whether the compact layout
should get a header or a visible resting mark is a design decision that is not made.

**Not observable on the test platform** (the standing exception): how the line looks on a screen.
Which quads are painted, their size, place and colour, and the held and hover states are tested.
To look at, on the Mac at 2x and on Windows at 100 %: the line is crisp and centred on the edge,
it follows the edge while dragging, and it is visible against the rows.

## Fix round 0.5.1 (package 4): the side panels, as built

What the maintainer decided on 2026-12-12 (question dialog): the right panel's edge is draggable
like the left one's; each side panel collapses to a thin strip with its name ("Details", and
"Branches" for the left panel); the arrow on the strip is replaced by our own drawing of a
window with a side bar; Cmd+B (Ctrl+B) toggles the left panel and Cmd+Alt+B (Ctrl+Alt+B) the right
one, both also commands of the finder. The sizes and the collapsed state are saved, one set for
all tabs. Everything below that is not in that list is a working choice of the package's author or
of the orchestrator (none was asked, each can be changed).

**What the user sees.**

- Dividers can be found. The 6 point strip stays invisible at rest. Under the pointer a line of
  2 points shows in the middle of it, in the accent colour at 60 %; while the divider is dragged
  the line is the accent, solid, wherever the pointer is. This is the orchestrator's rule for
  every divider; the graph's own edges use the same two colours (`hover_line()`, `held_line()`,
  `LINE_WIDTH`).
- The right panel's edge is the shared divider: same numbers as before (380 default, 280 minimum,
  640 maximum, the centre keeps 360), a double-click puts it back, one save at the end of a drag
  and none while it moves (the old code saved on every move), the window shows less in a small
  window and keeps the saved width.
- The left panel collapses to a strip 28 points wide, the width of the right panel's, with the
  glyph at the top and "Branches" written down it, one letter under the other. A click anywhere
  on the strip opens the panel. The left panel's own edge is not drawn while it is collapsed, and
  the centre takes the room. A collapsed strip never gives way in a small window: only the open
  panels do, the right one first.
- The control that collapses a panel is the glyph, in the panel's header: for the right panel
  where the arrow was; for the left panel at the right end of the filter box's row, which gave up
  36 points of its width for it. Tooltips: "Hide branches" and "Show branches", "Hide details" and
  "Show details", each followed by the shortcut in brackets (on macOS the symbols, as `Hide
  details (⌥⌘B)`; on Windows `Hide details (Ctrl+Alt+B)`).
- The glyph is our own drawing on the toolbar icons' mechanism (stroked paths on a 24 by 24
  grid): a rounded rectangle and a vertical bar near the left edge for the left panel, near the
  right edge for the right panel (the mirror image).
- The finder lists "Hide branches panel" or "Show branches panel", and "Hide details panel" or
  "Show details panel" (the second existed; both now show their key). The View menu has "Toggle
  Branches Panel" and "Toggle Details Panel".

**Working choices.**

- What is saved. The left panel's collapsed state is saved (`layout.left_collapsed`, written only
  when on) and restored at start, one for all tabs; a settings file of 0.5.0 has no such key and
  starts with the panel open. Nothing is saved for the right panel's collapse (the orchestrator
  suggested `panel.details_collapsed`): its state follows the selection, and a choice by hand
  holds only until the selection changes (`shell/collapse.rs`). At a restart nothing is selected,
  so the panel is collapsed whatever was saved; a saved choice could only matter by keeping the
  panel closed when a commit is selected, which would change the rule. The rule was kept and the
  existing key is carried through unchanged.

  **Open question for the maintainer** (not decided): should a details panel the user closed by
  hand stay closed (and one opened by hand stay open) across selection changes, and across
  restarts? Today's rule (2026-12-10) ends the manual choice at the next selection change, so
  nothing is saved for the right panel.
- While the left panel is collapsed its content is not built: no list, no filter box, no
  scrollbar. The panel's entity stays, so the filter text, the scroll position and the folds are
  there when it opens. Refs that change while the panel is away (a checkout, a new branch) are
  not built while it is away; they are read at the moment it opens, before its first frame, so
  that no frame shows the old tick or a missing row. The ahead and behind step still starts only
  after a frame that draws the panel.
- Keyboard focus. If the filter box had the keyboard when the left panel collapses (by key,
  click or finder), the keyboard goes to the page's graph, diff or history, at the next frame.
  If something else had it (the search box), it stays there.
- The graph's layout (the wide or the compact form) follows the centre both panels would leave
  when open, as it did for the right panel, so collapsing the left panel gives the message column
  more room and switches no layout.
- The keys. Cmd+B (Ctrl+B) works everywhere in the window, in a text box too (it types nothing).
  Cmd+Alt+B works everywhere on macOS. On Windows Ctrl+Alt+B is bound outside text boxes only
  (`!TextInput`), because Ctrl+Alt is how AltGr arrives and AltGr+B types a character on some
  keyboards (Czech and Slovak); not tried on those keyboards. Toggling the right panel with
  nothing selected does what a click on its strip or its arrow does: it opens by hand, and the
  next toggle closes it. Neither key moves the keyboard (the right panel has nothing that takes
  it). The keys work with the graph, a diff or the file history on the screen, and do nothing
  behind the finder, as the window's other keys.
- No clash. Every key the product binds, on both systems: Cmd+O, W, F, R, Q, P, Shift+P, 1 to 9
  and the text box's Cmd+A, C, X, V, Left, Right on macOS; Ctrl+O, W, F, R, P, Shift+P, 1 to 9,
  F5 and Ctrl+A, C, X, V on Windows; Ctrl+Tab and Ctrl+Shift+Tab on both; plain keys (arrows,
  Home, End, Page keys, Enter, Escape, Backspace, Delete) in the contexts of the graph, the diff,
  the history, the file view, the menus and the text box. None is B. A test asks the key map of
  the host and finds exactly one binding for each of the two keys; the other system is checked
  against the written list.
- The finder's "details" command keeps its rule (it needs a tab open); the branches command works
  with none, as the keys do.

**Not seen by eye.** The look of the hover and held lines, the glyph, the strips, the tooltips;
that the divider is easy to find; the keys on a real keyboard and on Windows. All is tested on the
headless test platform only.

## Fix round 0.5.1 (package 5): the dividers of the file history screen, as built

Maintainer decisions of 2026-12-12 (decisions 3 to 5 of the round): the list of commits and the
blame gutter get a draggable edge, each with a minimum and a maximum, a double-click puts it back
to its default, a window that is too narrow shows less and keeps the saved size, and the sizes are
saved in the settings file, one set for all tabs. The rest below is the author's working choices,
not decisions.

- The list's edge is the shared divider (`layout.history_list`), on the inner edge of the list,
  between it and the Diff / File view. Default 304 (its width until 0.5.0), minimum 220, maximum
  560. The Diff / File view keeps at least 320 when the row allows it, and a drag never takes more.
- The gutter's edge is the shared divider (`layout.blame_gutter`), one strip over the body of the
  File view, which does not scroll, never one per line. Default 216 (its width until 0.5.0),
  minimum 140, maximum 400. The code keeps at least 160 past the gutter and the line numbers. The
  strip is part of the text body, which is drawn only with the text shown and blame on: with
  blame off, on the Diff side (the File view is not drawn at all) or when a notice replaces the
  text, nothing draws it. The gutter keeps its width in a short File view as a drawn size only;
  the saved size is not touched. The strip covers the last 6 pixels of the gutter, including its 3
  pixel colour band, so the band has no tooltip or click of its own there.
- The row's length is handed down, not measured: the main window gives the history screen the
  centre's width each frame (one line in `MainView::render`, next to the graph's), the screen gives
  the File view the width it keeps for it, and the File view reads it, the window's sizes and the
  saved gutter width once per frame, not per line. A screen drawn with no length given (no window
  of ours) cuts nothing and has no room limit. The window's `Entity<Sizes>` reaches the screen at
  construction (`HistoryEnv::sizes`).
- What an entry shows at a width (`file_view/gutter.rs`): the avatar and the short hash always;
  the author name is what stretches and is cut with an ellipsis, so it gives way first; the age is
  hidden when the author would keep less than about 56 pixels, that is below 207 pixels
  (the sum of an entry's parts: padding, avatar, gaps, the room of an age and of a hash, the
  band). At the default 216 the age shows as it always did. At 400 the author has about 250 pixels.
  The pinned entry is the same element and follows the same width.
- Not done: the look of the strip (its hover line) is package 4's; nothing was looked at on a
  screen.

## Fix round 0.5.1 (allocation trim): the icons and the panel controls, as built

Not a maintainer decision: a job of the round, from an independent count of the allocations of
one full-window redraw (`tests/graph_alloc.rs`). The side panels (package 4) had added 72 to the
count and the icon painter 257 even in 0.5.0. Looks and behaviour are unchanged.

- **Icons.** Every icon is drawn through `shell/left_panel/icons.rs`. Its path was built (the
  stroke outline, the curves, the boxed result) on every frame. It is now built once per place
  and kept: a thread-local cache keyed by the icon, its size, its stroke and its origin, each as
  the exact bits of the number, so a size or stroke change or a moved icon is just another key and
  nothing can be stale. The scale factor is not in the key, unlike the stash head's shape: the
  path is in logical pixels and GPUI bins it for the display's scale when it is painted. The cache
  is two generations of at most 128 paths (at most 256 held, a path is 40 bytes a curve and an icon
  has 8 to 60 curves, so at most about 600 KB, normally far less); the young generation becomes the old
  one when it is full, a path used while old moves back. Both maps are made with their room, so a
  hit or an insert allocates nothing. Working choice: 128 is what a tall branch list with chevrons
  needs (about 90 icons); a frame with more than 128 different icons would rebuild some each frame,
  as before the cache. A test builds every icon at every size and stroke in use (the 12 pairs of the
  `icon(..)` calls), at positions of scale 1 and of scale 2, and checks the cached path is the same (compared by its debug form) as the one the
  old painter built.
- **An icon is its own element** (`IconElement`), not a canvas with two boxed closures. A test
  checks it is as wide as asked in a wide and in a narrow row, as before.
- **Panel strips and controls.** The click listener was boxed a second time in `panel_strip.rs`
  and in the left panel; no longer. The tooltips were already built lazily (only the closure is
  registered) from texts built once, and the strip's labels are static slices already. Not
  changed, working choices: the stacked letters stay one element per letter (the tests, and the
  look, are per letter; one multi-line text would save an estimated 30 allocations (not measured) but changes the
  elements the tests read), and the `debug_selector` strings (a `String` per call) exist only in
  test builds, so they are in the counts here but not in the application.
- **Figures** (500 commits, one redraw, after four warm-up redraws), wide / compact, left panel
  open: 2641 / 1965 in 0.5.0; 2715 / 2039 before this job; 2459 / 1784 after. Left panel
  collapsed: 2298 / 1622 before (measured with the same test on `721b0bf4`), 2230 / 1555 after. The target, below
  the 0.5.0 base, is met by 182 / 181. Measured with painting switched off for a run: what is left of the icons is
  about 3 allocations an icon for GPUI's binning of the painted path (36 of the 2459 wide, with
  the left panel open) and one box an icon for the element; the rest is GPUI's own work for the
  rows in view and the panels, my reading, not itemised.
- Measured by the reviewer (not by me): a frame with up to 129 icons rebuilds none; 150 rebuild
  26, 200 rebuild 106, 256 or more rebuild all of them. A frame in which every icon misses (a
  scroll step, a resize) is still about 120 allocations cheaper than before this job (300 branches,
  1800 by 900: 4285 to 4368 before, 4167 to 4249 now). Memory: a full cache of the largest paths is
  about 590 KB, a normal session holds about 50 to 150 KB, and nothing frees the cache when
  scrolling stops. A key without the origin is not possible with the pinned GPUI: a built `Path`
  cannot be translated.
- Method, said plainly: the bounds in `graph_alloc.rs` were set from measurement after the code,
  not as a failing test first. The cache itself and the icon equality test were written test
  first (a `Red:` commit). The tests of the generations (the bound reached and never passed during
  the drawing, a path found in the old generation and moved back) were added after review; the
  mutations `>=` to `>` on the full-generation test, a `GENERATION` of 100000, no move-back and
  no look in the old generation each fail a test now.
- Working choices, left as they are: the key has the icon's place in it because GPUI cannot move a
  built path, so while the branch list scrolls every frame misses for the icons that moved (the
  cost is what it was before the cache, plus one insert); `IconElement` saves 16 allocations
  (3 with the left panel collapsed) and the target was met without it, kept because it is a small
  element with the same layout and a test for it; the logo (`logo.rs`) still builds its paths
  per frame, but it is drawn only in the About card, not in the window's redraw.
- Painted under the standing exception (not observable by tests): `paint_path` of the cached path
  in `icons.rs`; its geometry is tested through the path's debug form.

## After iteration 5: code review and documentation

| Topic | Decision | Date |
|---|---|---|
| Closing milestone 1 | At the end of milestone 1 there will be one or more iterations of code review and documentation, and milestone 1 cannot be called complete before them. Their number and content are decided in an interview when iteration 5 is done. The maintainer then tries it on the Mac and in the Windows virtual machine before milestone 2 is planned. | 2026-12-06 |

## Open

- Language, frameworks and architecture: see
  [docs/architecture/decisions.md](../architecture/decisions.md).
- The roadmap is written: [docs/roadmap.md](../roadmap.md).
