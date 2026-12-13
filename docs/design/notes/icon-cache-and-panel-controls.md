# Fix round 0.5.1 (allocation trim): the icons and the panel controls, as built

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the icon cache and the panel controls (fix round 0.5.1, allocation trim). Records this note serves: [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](../../decisions/design/0122-collapsible-side-panels.md). This job was not a maintainer decision. Its two open points (the cache's size and the stacked letters) are listed in the roadmap's fix round 0.5.1 outcome as items 10 and 11. These records treat them as points about allocations rather than design, so they have no record here.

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
