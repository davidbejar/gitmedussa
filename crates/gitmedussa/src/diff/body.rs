//! The body of the diff: the rows of one layout, painted by one canvas.
//!
//! Only the rows in view are laid out and painted, whatever the size of the diff: the row map
//! ([`super::rows`]) says which rows a scroll position shows, the engine hands out those rows
//! alone, and the text of a line is shaped once into a small cache that is bounded by the rows in
//! view. Nothing a frame does is proportional to the number of rows or to the length of a line
//! (a line is cut at [`super::display::MAX_LINE_BYTES`]).
//!
//! The word-level marks are lazy the same way: a pair of lines is compared when its row is first
//! painted with word diff on, and the result (display ranges, drawn as quads behind the text, so
//! switching word diff on and off reshapes nothing) is cached in a cache bounded like the text's.
//!
//! This is the one piece of the view that paints with quads and shaped text instead of elements.
//! GPUI's test platform cannot see pixels, so what is painted is read back in two ways: the quads
//! of the frame (`Window::painted_quads`) and [`PaintedBody`], which, when recording is on
//! ([`super::DiffView::record_painted`]), every frame refills with the rows it laid out and the
//! texts it shaped.
//!
//! # Layouts that are not ready
//!
//! The split and inline layouts pair every block of the file when they are built. For a large file
//! that is done off the UI thread ([`BodyState::request`] hands back a [`BuildJob`]); until it
//! arrives the rows of the layout before keep being painted, and the reading position is carried
//! over when it does.

use super::display::{
    compose, display_line, display_ranges, truncation_marker, Piece, NO_NEWLINE_MARKER,
};
use super::model::{Side, TextDiff};
use super::rows::{anchor_of, row_of, Anchor, Layout, Row, RowMap, HEADER_H, LINE_H};
use super::scroll::ScrollState;
use super::width::{WidthScan, SLICE_LINES};
use crate::theme;
use gitmedussa_core::diff::{BlockPairs, Context, FileDiff, LineEnding, LinePair, SegmentKind};
use gpui::{
    canvas, fill, pattern_slash, point, px, quad, size, App, Bounds, ContentMask, Corners, Font,
    FontWeight, Hsla, Pixels, Rgba, ShapedLine, SharedString, StrikethroughStyle, Styled,
    TextAlign, TextRun, Window,
};
use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// What kind of row was painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintedKind {
    /// A hunk header.
    Header,
    /// An unchanged line.
    Context,
    /// A removed line (unified and inline layouts).
    Removed,
    /// An added line (unified and inline layouts).
    Added,
    /// A row of the split layout with lines that are not compared: a removed line, an added
    /// line, or both.
    Changed,
    /// A row of the split layout with a removed line and the line it was compared with.
    Paired,
    /// A row of the inline layout with a removed line and the line it was compared with, merged.
    Merged,
}

/// What a marked stretch of a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    /// Words only in the old line.
    Removed,
    /// Words only in the new line.
    Added,
}

/// A marked stretch of the text of a painted row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaintedMark {
    /// Which text of the row: 0 for the one text of a single-column row and for the left half of
    /// a split row, 1 for the right half.
    pub text: usize,
    /// The bytes of that text (the text as drawn, in [`PaintedRow::texts`]).
    pub range: Range<usize>,
    /// What it is.
    pub kind: MarkKind,
}

/// One row of the last frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedRow {
    /// The row number in the layout.
    pub row: u32,
    /// Its top, in pixels from the top of the body.
    pub top: f32,
    /// Its height.
    pub height: f32,
    /// What it is.
    pub kind: PaintedKind,
    /// The old line number shown (1-based), if any.
    pub old: Option<u32>,
    /// The new line number shown (1-based), if any.
    pub new: Option<u32>,
    /// The text that was shaped: in a single-column layout, the one text in `[0]`; in the split
    /// layout, the old side in `[0]` and the new side in `[1]`.
    pub texts: [Option<SharedString>; 2],
    /// The word-level marks drawn on the texts.
    pub marks: Vec<PaintedMark>,
}

/// The hunk header pinned at the top of the last frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedSticky {
    /// The hunk.
    pub hunk: usize,
    /// The top of its strip, in pixels from the top of the body (0, or less while pushed out).
    pub y: f32,
}

/// What the last frame laid out and painted: refilled every frame into one reused buffer when
/// recording is on. For tests and for debugging.
#[derive(Clone, Debug, Default)]
pub struct PaintedBody {
    /// The layout painted; `None` before the first frame with a text diff.
    pub layout: Option<Layout>,
    /// The visible rows, top to bottom.
    pub rows: Vec<PaintedRow>,
    /// The pinned hunk header, if any.
    pub sticky: Option<PaintedSticky>,
    /// The longest text handed to the text system for the visible rows, in bytes.
    pub longest_shaped_bytes: usize,
    /// How many texts were shaped (cache misses) in this frame.
    pub shaped: usize,
    /// The entries the caches hold after this frame, all four together.
    pub cache_len: usize,
    /// The entries this frame used, all four together.
    pub cache_used: usize,
    /// How far the text of the rows was scrolled to the left, in pixels: one value for both
    /// sides of a split row.
    pub text_scroll_left: f32,
    /// How many write controls were drawn in this frame: a hunk header's pair of buttons counts
    /// one, and so does a pick box.
    pub write_controls: usize,
}

/// How many caches there are ([`PaintedBody::cache_len`] is bounded per cache).
pub const CACHES: usize = 4;
/// What every cache may hold beyond twice the entries a frame used.
pub const CACHE_SLACK: usize = 64;

// ---- Geometry, from the mockup's grid (48px 48px 22px text; split: 48px 22px text) --------------

/// The size of the code font.
const CODE_SIZE: f32 = 12.5;
/// The size of the line numbers and of the hunk range.
const SMALL_SIZE: f32 = 11.5;
/// The size of the labels of the hunk header's buttons.
const UI_SIZE: f32 = 12.;
/// The width of a line-number column.
const NUM_W: f32 = 48.;
/// The width of the column of the `+` and `−` marks.
const MARK_W: f32 = 22.;
/// The space right of a number.
const NUM_PAD: f32 = 8.;
/// The space after the longest line, at the end of the horizontal scroll.
const TEXT_PAD_RIGHT: f32 = 16.;
/// Where text starts in the single-column layouts.
const UNIFIED_TEXT_X: f32 = 2. * NUM_W + MARK_W;
/// Where text starts in a half of the split layout.
const SPLIT_TEXT_X: f32 = NUM_W + MARK_W;
/// The width of the scrollbars' tracks, kept clear of the hunk header's buttons.
const TRACK_ROOM: f32 = 14.;
/// The room under the last row, so that it is not under the horizontal scrollbar.
pub const BOTTOM_PAD: f64 = 24.;
/// The stripes of the empty half of a split row, in pixels.
const HATCH: f32 = 7.;
/// The most lines (old and new together) for which the split and inline layouts are built on the
/// UI thread: about 2.4 ms per 20,000 lines. A larger diff, or one with very many hunks, is built
/// in the background.
pub const FOREGROUND_BUILD_LINES: u32 = 40_000;
/// The most hunks for which a layout is built on the UI thread.
pub const FOREGROUND_BUILD_HUNKS: usize = 2_000;

/// What a text in the cache is, so that one text is shaped once for every frame that shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    /// A line of one side's file, by index.
    Line(Side, u32),
    /// A line made of the old and the new line of a pair (the inline layout).
    Inline(LinePair),
    /// A line number (1-based).
    Number(u32),
    /// The `@@ -a,b +c,d @@` text of a hunk.
    Range(u32),
    /// The mark of a removed, added or changed line.
    Mark(char),
    /// A fixed label of the hunk header.
    Label(&'static str),
}

/// A cache bounded by what the frames show: an entry that a frame did not use is dropped when the
/// cache holds more than twice what that frame used (plus a little), so after a frame it holds at
/// most `2 * used + CACHE_SLACK`, and scrolling back and forth costs nothing.
struct Cache<K, V> {
    map: HashMap<K, (V, u64)>,
    frame: u64,
    used: usize,
    misses: usize,
}

impl<K, V> Default for Cache<K, V> {
    fn default() -> Self {
        Cache {
            map: HashMap::new(),
            frame: 0,
            used: 0,
            misses: 0,
        }
    }
}

impl<K: Hash + Eq + Copy, V: Clone> Cache<K, V> {
    fn begin_frame(&mut self) {
        self.frame += 1;
        self.used = 0;
        self.misses = 0;
    }

    fn get(&mut self, key: K, make: impl FnOnce() -> V) -> V {
        if let Some((value, frame)) = self.map.get_mut(&key) {
            if *frame != self.frame {
                *frame = self.frame;
                self.used += 1;
            }
            return value.clone();
        }
        let value = make();
        self.misses += 1;
        self.used += 1;
        self.map.insert(key, (value.clone(), self.frame));
        value
    }

    fn end_frame(&mut self) {
        if self.map.len() > 2 * self.used + CACHE_SLACK {
            let frame = self.frame;
            self.map.retain(|_, (_, seen)| *seen == frame);
        }
    }

    fn clear(&mut self) {
        self.map.clear();
    }
}

/// The marks of a pair of lines, as display ranges of each line's drawn text.
#[derive(Debug, Default)]
struct PairMarks {
    old: Vec<Range<usize>>,
    new: Vec<Range<usize>>,
}

/// The merged line of the inline layout: what is drawn, and which stretches are marked.
#[derive(Debug)]
struct InlineText {
    /// The text without markers.
    text: String,
    /// Source bytes left out by the cap.
    omitted: usize,
    /// Whether the new line has no newline at the end of the file.
    no_newline: bool,
    marks: Vec<(Range<usize>, MarkKind)>,
}

/// The marks of one text, to paint and to record, borrowed from what the cache holds: nothing is
/// built for a frame that finds its marks in the cache.
#[derive(Clone, Copy)]
enum Marks<'a> {
    None,
    /// All of one kind (a half of a pair).
    Same(&'a [Range<usize>], MarkKind),
    /// Of both kinds (the merged line of the inline layout).
    Mixed(&'a [(Range<usize>, MarkKind)]),
}

impl Marks<'_> {
    fn each(self, mut f: impl FnMut(&Range<usize>, MarkKind)) {
        match self {
            Marks::None => {}
            Marks::Same(ranges, kind) => ranges.iter().for_each(|r| f(r, kind)),
            Marks::Mixed(marks) => marks.iter().for_each(|(r, kind)| f(r, *kind)),
        }
    }
}

/// The caches of one document.
#[derive(Default)]
struct Caches {
    shape: Cache<Key, ShapedLine>,
    blocks: Cache<u32, Rc<BlockPairs>>,
    words: Cache<LinePair, Option<Rc<PairMarks>>>,
    inline: Cache<LinePair, Option<Rc<InlineText>>>,
}

impl Caches {
    fn begin_frame(&mut self) {
        self.shape.begin_frame();
        self.blocks.begin_frame();
        self.words.begin_frame();
        self.inline.begin_frame();
    }

    fn end_frame(&mut self) {
        self.shape.end_frame();
        self.blocks.end_frame();
        self.words.end_frame();
        self.inline.end_frame();
    }

    fn clear(&mut self) {
        self.shape.clear();
        self.blocks.clear();
        self.words.clear();
        self.inline.clear();
    }

    fn len(&self) -> usize {
        self.shape.map.len() + self.blocks.map.len() + self.words.map.len() + self.inline.map.len()
    }

    fn used(&self) -> usize {
        self.shape.used + self.blocks.used + self.words.used + self.inline.used
    }
}

/// Fonts and the width of one character, taken from the text system once.
struct Metrics {
    mono: Font,
    ui: Font,
    ui_bold: Font,
    /// The advance of a code character, in pixels.
    cell: f32,
}

/// A reading position: a line of one of the files, and how far into its row the top of the view
/// is. It means the same in every layout and every context.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Position {
    anchor: Anchor,
    into: f64,
}

/// What [`BodyState::request`] says about a layout.
pub(super) enum Request {
    /// It is installed: the rows of the layout are painted from the next frame.
    Ready,
    /// It must be built: run the job off the UI thread and hand the result to
    /// [`BodyState::install`].
    Build(BuildJob),
    /// It is being built already.
    Waiting,
}

/// Everything needed to build a [`RowMap`] away from the body. `Send`.
pub(super) struct BuildJob {
    generation: u64,
    diff: Arc<FileDiff>,
    old: Arc<Vec<u8>>,
    new: Arc<Vec<u8>>,
    layout: Layout,
    gap: bool,
}

impl BuildJob {
    /// Builds the map (the work that is too much for the UI thread).
    pub(super) fn run(self) -> (u64, RowMap) {
        let map = RowMap::build(self.diff, &self.old, &self.new, self.layout, self.gap);
        (self.generation, map)
    }
}

fn map_index(layout: Layout) -> usize {
    match layout {
        Layout::Unified => 0,
        Layout::Split => 1,
        Layout::Inline => 2,
    }
}

struct Inner {
    text: Option<TextDiff>,
    /// The layout asked for.
    wanted: Layout,
    /// The map that is painted: the wanted layout once it is installed, until then the one
    /// before.
    current: Option<Rc<RowMap>>,
    /// The maps built for the text as it is now, by layout.
    spare: [Option<Rc<RowMap>>; 3],
    /// The position to return to when the first map of a new text is installed (there is no map
    /// to read it from then).
    kept: Option<Position>,
    generation: u64,
    /// The layouts being built in the background for the text as it is now, by layout.
    building: [bool; 3],
    caches: Caches,
    metrics: Option<Metrics>,
    widths: WidthScan,
    /// The widest shaped text so far, in pixels; widens the horizontal scroll when a line turns
    /// out wider than its byte count suggested (tabs, a marker).
    observed: f32,
    /// Word-level marks are drawn.
    words: bool,
    painted: PaintedBody,
}

/// Everything the body shares between the view, the painting and the scrollbars.
pub(super) struct BodyState {
    pub(super) scroll: Rc<ScrollState>,
    /// The row under the pointer and whether the pointer is in the right half.
    hover: Cell<Option<(u32, bool)>>,
    /// The top left of the body in the window, as the last frame placed it.
    origin: Cell<(f32, f32)>,
    /// The pinned header of the last frame: `(hunk, y)`.
    sticky: Cell<Option<(usize, f32)>>,
    /// Whether [`PaintedBody`] is filled.
    record: Cell<bool>,
    /// The write controls (hunk buttons, pick boxes) are drawn.
    controls: Cell<bool>,
    inner: RefCell<Inner>,
}

fn changed_row(kind: PaintedKind) -> bool {
    !matches!(kind, PaintedKind::Header | PaintedKind::Context)
}

/// Whether the layouts of `text` are too much work for the UI thread (and so is a copy of its
/// line tables): at least [`FOREGROUND_BUILD_LINES`] lines in the two files, or
/// [`FOREGROUND_BUILD_HUNKS`] hunks.
pub(super) fn is_large(text: &TextDiff) -> bool {
    let lines = text.diff().old_line_count() + text.diff().new_line_count();
    lines >= FOREGROUND_BUILD_LINES || text.diff().hunks().len() >= FOREGROUND_BUILD_HUNKS
}

fn hunk_gap(text: &TextDiff) -> bool {
    !matches!(
        text.options().context,
        Context::WholeFile | Context::WholeFileWithHeaders
    )
}

impl BodyState {
    pub(super) fn new(layout: Layout, words: bool) -> BodyState {
        BodyState {
            scroll: Rc::default(),
            hover: Cell::new(None),
            origin: Cell::new((0., 0.)),
            sticky: Cell::new(None),
            record: Cell::new(false),
            controls: Cell::new(false),
            inner: RefCell::new(Inner {
                text: None,
                wanted: layout,
                current: None,
                spare: [None, None, None],
                kept: None,
                generation: 0,
                building: [false; 3],
                caches: Caches::default(),
                metrics: None,
                widths: WidthScan::default(),
                observed: 0.,
                words,
                painted: PaintedBody::default(),
            }),
        }
    }

    pub(super) fn set_recording(&self, on: bool) {
        self.record.set(on);
        if !on {
            self.inner.borrow_mut().painted = PaintedBody::default();
        }
    }

    pub(super) fn set_controls(&self, on: bool) {
        self.controls.set(on);
    }

    pub(super) fn set_words(&self, on: bool) {
        self.inner.borrow_mut().words = on;
    }

    /// Shows `text` (or nothing): the maps, the caches and the width start over, and the scroll
    /// position is `keep` once the first map is installed (the top without it).
    pub(super) fn set_text(&self, text: Option<TextDiff>, keep: Option<Position>) {
        let mut inner = self.inner.borrow_mut();
        inner.text = text;
        inner.current = None;
        inner.spare = [None, None, None];
        inner.kept = keep;
        inner.generation += 1;
        inner.building = [false; 3];
        inner.caches.clear();
        inner.widths = WidthScan::default();
        inner.observed = 0.;
        inner.painted = PaintedBody::default();
        self.scroll.force_top(0.);
        self.scroll.set_left(0.);
        self.hover.set(None);
        self.sticky.set(None);
    }

    /// The same text with another context: the row tables are stale, the rows painted stay until
    /// the new ones are installed, and the caches stay (they are keyed by file lines).
    pub(super) fn set_context(&self, text: TextDiff) {
        let mut inner = self.inner.borrow_mut();
        inner.text = Some(text);
        inner.spare = [None, None, None];
        inner.generation += 1;
        inner.building = [false; 3];
    }

    /// Whether the body has a text (rows or not).
    pub(super) fn has_text(&self) -> bool {
        self.inner.borrow().text.is_some()
    }

    /// Whether rows are being painted.
    pub(super) fn has_rows(&self) -> bool {
        self.inner.borrow().current.is_some()
    }

    /// Whether a layout is being built in the background.
    pub(super) fn is_building(&self) -> bool {
        self.inner.borrow().building.contains(&true)
    }

    /// The reading position now, from the rows that are painted.
    pub(super) fn position(&self) -> Option<Position> {
        let inner = self.inner.borrow();
        let map = inner.current.as_ref()?;
        let top = self.scroll.top();
        let row = map.row_at(top);
        Some(Position {
            anchor: anchor_of(map, row)?,
            into: (top - map.row_top(row)).max(0.),
        })
    }

    /// Asks for `layout`: installs it when it is built, builds it when it is small, and hands
    /// back a job when it is not.
    pub(super) fn request(&self, layout: Layout) -> Request {
        let mut inner = self.inner.borrow_mut();
        inner.wanted = layout;
        let Some(text) = inner.text.clone() else {
            return Request::Ready;
        };
        let slot = map_index(layout);
        if let Some(map) = inner.spare[slot].clone() {
            self.install_map(&mut inner, map);
            return Request::Ready;
        }
        let lines = text.diff().old_line_count() + text.diff().new_line_count();
        let large = is_large(&text);
        if !large || layout == Layout::Unified && lines < 8 * FOREGROUND_BUILD_LINES {
            let map = Rc::new(RowMap::build(
                text.diff_shared(),
                text.old(),
                text.new_bytes(),
                layout,
                hunk_gap(&text),
            ));
            inner.spare[slot] = Some(map.clone());
            self.install_map(&mut inner, map);
            return Request::Ready;
        }
        if inner.building[slot] {
            return Request::Waiting;
        }
        let generation = inner.generation;
        inner.building[slot] = true;
        Request::Build(BuildJob {
            generation,
            diff: text.diff_shared(),
            old: text.old_shared(),
            new: text.new_shared(),
            layout,
            gap: hunk_gap(&text),
        })
    }

    /// Installs a map built away from the body, unless the text changed meanwhile. True when it
    /// was installed.
    pub(super) fn install(&self, generation: u64, map: RowMap) -> bool {
        let mut inner = self.inner.borrow_mut();
        if generation != inner.generation {
            return false;
        }
        let layout = map.layout();
        inner.building[map_index(layout)] = false;
        let map = Rc::new(map);
        inner.spare[map_index(layout)] = Some(map.clone());
        if layout == inner.wanted {
            self.install_map(&mut inner, map);
        }
        true
    }

    /// Paints `map` from now on, at the reading position the rows painted so far had (or the one
    /// that was kept for the text).
    fn install_map(&self, inner: &mut Inner, map: Rc<RowMap>) {
        let position = inner
            .current
            .as_ref()
            .and_then(|current| {
                let top = self.scroll.top();
                let row = current.row_at(top);
                Some(Position {
                    anchor: anchor_of(current, row)?,
                    into: (top - current.row_top(row)).max(0.),
                })
            })
            .or(inner.kept.take());
        let top = position.map_or(0., |p| {
            let row = row_of(&map, p.anchor);
            map.row_top(row) + p.into.min((map.row_height(row) - 1.).max(0.))
        });
        inner.current = Some(map);
        inner.kept = None;
        self.scroll.force_top(top);
        self.hover.set(None);
        self.sticky.set(None);
    }

    /// The layout of the rows that are painted.
    pub(super) fn shown_layout(&self) -> Option<Layout> {
        self.inner.borrow().current.as_ref().map(|m| m.layout())
    }

    pub(super) fn row_count(&self) -> u32 {
        self.inner
            .borrow()
            .current
            .as_ref()
            .map_or(0, |m| m.row_count())
    }

    /// Scrolls so that `row` is the first row shown.
    pub(super) fn scroll_to_row(&self, row: u32) {
        let inner = self.inner.borrow();
        if let Some(map) = &inner.current {
            self.scroll
                .force_top(map.row_top(row.min(map.row_count().saturating_sub(1))));
        }
    }

    /// The row under a point `y` pixels below the top of the body, if there is one. The pinned
    /// header covers the rows under it.
    pub(super) fn row_at(&self, y: f32) -> Option<u32> {
        if self
            .sticky
            .get()
            .is_some_and(|(_, top)| y < top + HEADER_H as f32)
        {
            return None;
        }
        let inner = self.inner.borrow();
        let map = inner.current.as_ref()?;
        let at = self.scroll.top() + f64::from(y);
        (at >= 0. && at < map.content_height()).then(|| map.row_at(at))
    }

    pub(super) fn set_hover(&self, hover: Option<(u32, bool)>) -> bool {
        self.hover.replace(hover) != hover
    }

    pub(super) fn hover(&self) -> Option<(u32, bool)> {
        self.hover.get()
    }

    /// Where the body is in the window, as the last frame placed it.
    pub(super) fn origin(&self) -> (f32, f32) {
        self.origin.get()
    }

    pub(super) fn painted(&self) -> Ref<'_, PaintedBody> {
        Ref::map(self.inner.borrow(), |inner| &inner.painted)
    }
}

/// The canvas that measures and paints the body.
pub(super) fn body_canvas(state: Rc<BodyState>) -> impl gpui::IntoElement {
    let measure = Rc::clone(&state);
    canvas(
        move |bounds, window, cx| prepaint(&measure, bounds, window, cx),
        move |bounds, (), window, cx| paint(&state, bounds, window, cx),
    )
    .absolute()
    .size_full()
}

fn colour(rgba: Rgba) -> Hsla {
    Hsla::from(rgba)
}

/// The width the text of a row has to scroll in, and the pane it scrolls in.
fn text_pane(layout: Layout, viewport_w: f32) -> f32 {
    match layout {
        Layout::Unified | Layout::Inline => viewport_w - UNIFIED_TEXT_X,
        Layout::Split => (viewport_w / 2.).floor() - SPLIT_TEXT_X,
    }
}

fn prepaint(state: &BodyState, bounds: Bounds<Pixels>, window: &mut Window, _cx: &mut App) {
    let mut guard = state.inner.borrow_mut();
    let inner = &mut *guard;
    let viewport = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    state
        .origin
        .set((f32::from(bounds.origin.x), f32::from(bounds.origin.y)));
    if inner.metrics.is_none() {
        let mono = gpui::font(theme::MONO);
        let id = window.text_system().resolve_font(&mono);
        let cell = window
            .text_system()
            .advance(id, px(CODE_SIZE), '0')
            .map_or(CODE_SIZE * 0.6, |s| f32::from(s.width));
        let ui = window.text_style().font();
        let mut ui_bold = ui.clone();
        ui_bold.weight = FontWeight::SEMIBOLD;
        inner.metrics = Some(Metrics {
            mono,
            ui,
            ui_bold,
            cell,
        });
    }
    let (Some(map), Some(text)) = (inner.current.clone(), inner.text.as_ref()) else {
        state.scroll.set_extent(viewport, 0., 0.);
        return;
    };
    // One slice of the width scan per frame, and another frame while it is not done.
    if !inner.widths.done() {
        inner
            .widths
            .advance(map.diff(), text.old(), text.new_bytes(), SLICE_LINES);
        if !inner.widths.done() {
            window.request_animation_frame();
        }
    }
    let cell = inner.metrics.as_ref().map_or(7.5, |m| m.cell);
    let widest = inner.widths.widest() as f32 * cell;
    let content_w = widest.max(inner.observed) + TEXT_PAD_RIGHT;
    let max_left = f64::from(content_w - text_pane(map.layout(), viewport.0));
    let max_top = map.content_height() + BOTTOM_PAD - f64::from(viewport.1);
    state.scroll.set_pane(text_pane(map.layout(), viewport.0));
    state.scroll.set_extent(viewport, max_top, max_left);
}

/// The runs of one shaped text: `text_len` bytes in `colour`, with the stretches of `struck`
/// struck through, then `tail_len` bytes of markers in the muted colour.
fn runs(
    font: &Font,
    text_len: usize,
    colour: Hsla,
    struck: &[Range<usize>],
    tail_len: usize,
    tail: Hsla,
) -> Vec<TextRun> {
    let run = |len: usize, color: Hsla, strike: bool| TextRun {
        len,
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: strike.then_some(StrikethroughStyle {
            thickness: px(1.),
            color: Some(color),
        }),
    };
    let mut out = Vec::with_capacity(2 + 2 * struck.len());
    let mut at = 0;
    for range in struck {
        if range.start > at {
            out.push(run(range.start - at, colour, false));
        }
        if range.end > range.start {
            out.push(run(range.end - range.start, colour, true));
        }
        at = range.end.max(at);
    }
    if text_len > at || (out.is_empty() && tail_len == 0) {
        out.push(run(text_len - at, colour, false));
    }
    if tail_len > 0 {
        out.push(run(tail_len, tail, false));
    }
    out
}

/// What a frame needs to paint one row.
struct Frame<'a> {
    old: &'a [u8],
    new: &'a [u8],
    diff: &'a FileDiff,
    caches: &'a mut Caches,
    metrics: &'a Metrics,
    hover: Option<(u32, bool)>,
    /// The body in the window.
    bounds: Bounds<Pixels>,
    /// How far the text is scrolled to the left.
    left: f32,
    /// Word-level marks are drawn.
    words: bool,
    /// [`PaintedBody`] is filled.
    record: bool,
    /// The write controls are drawn.
    controls: bool,
    /// How many write controls this frame drew.
    controls_drawn: usize,
    /// Observed widths, for the horizontal scroll.
    widest_seen: f32,
    longest_bytes: usize,
}

impl Frame<'_> {
    fn shape_small(
        &mut self,
        key: Key,
        text: impl FnOnce() -> String,
        window: &Window,
    ) -> ShapedLine {
        let metrics = self.metrics;
        self.caches.shape.get(key, || {
            let text = text();
            let len = text.len();
            window.text_system().shape_line(
                text.into(),
                px(SMALL_SIZE),
                &runs(
                    &metrics.mono,
                    len,
                    colour(theme::muted()),
                    &[],
                    0,
                    colour(theme::muted()),
                ),
                None,
            )
        })
    }

    /// The shaped text of one line of a file, with its markers.
    fn shape_line(&mut self, side: Side, index: u32, window: &Window) -> Option<ShapedLine> {
        let (diff, old, new) = (self.diff, self.old, self.new);
        let line = match side {
            Side::Old => diff.old_line(old, index),
            Side::New => diff.new_line(new, index),
        }?;
        let (raw, ending) = (line.text, line.ending);
        let metrics = self.metrics;
        let shape = &mut self.caches.shape;
        Some(shape.get(Key::Line(side, index), || {
            let shown = display_line(raw);
            let mut text = shown.text;
            let text_len = text.len();
            if shown.omitted > 0 {
                text.push_str("  ");
                text.push_str(&truncation_marker(shown.omitted));
            }
            if ending == LineEnding::None {
                text.push_str("  ");
                text.push_str(NO_NEWLINE_MARKER);
            }
            let tail = text.len() - text_len;
            window.text_system().shape_line(
                text.into(),
                px(CODE_SIZE),
                &runs(
                    &metrics.mono,
                    text_len,
                    colour(theme::text()),
                    &[],
                    tail,
                    colour(theme::muted()),
                ),
                None,
            )
        }))
    }

    /// The merged text of a pair (the inline layout).
    fn inline_text(&mut self, pair: LinePair) -> Option<Rc<InlineText>> {
        let (diff, old, new) = (self.diff, self.old, self.new);
        self.caches.inline.get(pair, || {
            let (o, n) = (diff.old_line(old, pair.old)?, diff.new_line(new, pair.new)?);
            let no_newline = n.ending == LineEnding::None;
            let make = |pieces: &[Piece<'_, SegmentKind>]| {
                let (line, marks) = compose(pieces, |k| k != SegmentKind::Unchanged);
                let marks = marks
                    .into_iter()
                    .map(|(range, kind)| {
                        let kind = if kind == SegmentKind::Removed {
                            MarkKind::Removed
                        } else {
                            MarkKind::Added
                        };
                        (range, kind)
                    })
                    .collect();
                InlineText {
                    text: line.text,
                    omitted: line.omitted,
                    no_newline,
                    marks,
                }
            };
            let text = match diff.word_diff(old, new, pair) {
                Some(words) => {
                    let pieces: Vec<Piece<'_, SegmentKind>> = words
                        .segments()
                        .iter()
                        .filter_map(|s| {
                            let range = match s.kind {
                                SegmentKind::Removed => s.old.clone(),
                                _ => s.new.clone(),
                            };
                            let source = if s.kind == SegmentKind::Removed {
                                o.text
                            } else {
                                n.text
                            };
                            Some(Piece {
                                raw: source.get(range.start as usize..range.end as usize)?,
                                kind: s.kind,
                            })
                        })
                        .collect();
                    make(&pieces)
                }
                // Too long or too many words to compare: the new line, unmarked.
                None => make(&[Piece {
                    raw: n.text,
                    kind: SegmentKind::Unchanged,
                }]),
            };
            Some(Rc::new(text))
        })
    }

    fn shape_inline(&mut self, pair: LinePair, inline: &InlineText, window: &Window) -> ShapedLine {
        let metrics = self.metrics;
        self.caches.shape.get(Key::Inline(pair), || {
            let mut text = inline.text.clone();
            let text_len = text.len();
            if inline.omitted > 0 {
                text.push_str("  ");
                text.push_str(&truncation_marker(inline.omitted));
            }
            if inline.no_newline {
                text.push_str("  ");
                text.push_str(NO_NEWLINE_MARKER);
            }
            let tail = text.len() - text_len;
            let struck: Vec<Range<usize>> = inline
                .marks
                .iter()
                .filter(|(_, kind)| *kind == MarkKind::Removed)
                .map(|(range, _)| range.clone())
                .collect();
            window.text_system().shape_line(
                text.into(),
                px(CODE_SIZE),
                &runs(
                    &metrics.mono,
                    text_len,
                    colour(theme::text()),
                    &struck,
                    tail,
                    colour(theme::muted()),
                ),
                None,
            )
        })
    }

    /// The pair that removed line `old` is compared with, if any (word marks in the unified
    /// layout: pairs come from the block the line is in).
    fn pair_of(&mut self, row: Row) -> Option<LinePair> {
        let (diff, old, new) = (self.diff, self.old, self.new);
        let block = match row {
            Row::Removed { old } => diff.block_index_of_old_line(old)?,
            Row::Added { new } => diff.block_index_of_new_line(new)?,
            _ => return None,
        };
        let pairs = self.caches.blocks.get(block as u32, || {
            Rc::new(diff.pair_block(old, new, &diff.change_blocks()[block]))
        });
        match row {
            Row::Removed { old } => pairs.partner_of_old(old).map(|new| LinePair { old, new }),
            Row::Added { new } => pairs.partner_of_new(new).map(|old| LinePair { old, new }),
            _ => None,
        }
    }

    /// The marks of a pair, as display ranges of each line's text.
    fn marks_of(&mut self, pair: LinePair) -> Option<Rc<PairMarks>> {
        let (diff, old, new) = (self.diff, self.old, self.new);
        self.caches.words.get(pair, || {
            let words = diff.word_diff(old, new, pair)?;
            let (o, n) = (diff.old_line(old, pair.old)?, diff.new_line(new, pair.new)?);
            let spans = |iter: &mut dyn Iterator<Item = Range<u32>>| -> Vec<Range<usize>> {
                iter.map(|r| r.start as usize..r.end as usize).collect()
            };
            let non_empty = |ranges: Vec<Range<usize>>| -> Vec<Range<usize>> {
                ranges.into_iter().filter(|r| !r.is_empty()).collect()
            };
            let (_, removed) = display_ranges(o.text, &spans(&mut words.removed_spans()));
            let (_, added) = display_ranges(n.text, &spans(&mut words.added_spans()));
            Some(Rc::new(PairMarks {
                old: non_empty(removed),
                new: non_empty(added),
            }))
        })
    }

    fn paint_text_at(
        &mut self,
        shaped: &ShapedLine,
        origin: (f32, f32),
        height: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        shaped
            .paint(
                point(px(origin.0), px(origin.1)),
                px(height),
                TextAlign::Left,
                None,
                window,
                cx,
            )
            .ok();
    }

    /// Paints the text of a line in the pane that starts at `x0` (relative to the body) and is
    /// `pane_w` wide, scrolled by the frame's offset, with its marks behind it, and notes how wide
    /// it is.
    #[allow(clippy::too_many_arguments)]
    fn paint_pane_text(
        &mut self,
        shaped: &ShapedLine,
        marks: Marks<'_>,
        x0: f32,
        pane_w: f32,
        y: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.widest_seen = self.widest_seen.max(f32::from(shaped.width));
        if self.record {
            self.longest_bytes = self.longest_bytes.max(shaped.text.len());
        }
        let left = f32::from(self.bounds.left());
        let mask = ContentMask {
            bounds: Bounds::new(
                point(px(left + x0), px(y)),
                size(px(pane_w.max(0.)), px(LINE_H as f32)),
            ),
        };
        let origin = (left + x0 - self.left, y);
        window.with_content_mask(Some(mask), |window| {
            marks.each(|range, kind| {
                let from = origin.0 + f32::from(shaped.x_for_index(range.start));
                let to = origin.0 + f32::from(shaped.x_for_index(range.end));
                let tone = match kind {
                    MarkKind::Removed => theme::diff_word_removed(),
                    MarkKind::Added => theme::diff_word_added(),
                };
                window.paint_quad(quad(
                    Bounds::new(
                        point(px(from), px(y + 2.)),
                        size(px((to - from).max(0.)), px(LINE_H as f32 - 4.)),
                    ),
                    Corners::all(px(3.)),
                    colour(tone),
                    px(0.),
                    gpui::transparent_black(),
                    gpui::BorderStyle::default(),
                ));
            });
            self.paint_text_at(shaped, origin, LINE_H as f32, window, cx)
        });
    }

    fn paint_number(&mut self, n: u32, right: f32, y: f32, window: &mut Window, cx: &mut App) {
        let shaped = self.shape_small(Key::Number(n), || n.to_string(), window);
        let x = f32::from(self.bounds.left()) + right - NUM_PAD - f32::from(shaped.width);
        self.paint_text_at(&shaped, (x, y), LINE_H as f32, window, cx);
    }

    fn paint_mark(
        &mut self,
        mark: char,
        x: f32,
        y: f32,
        tone: Rgba,
        window: &mut Window,
        cx: &mut App,
    ) {
        let metrics = self.metrics;
        let shaped = self.caches.shape.get(Key::Mark(mark), || {
            let text = mark.to_string();
            window.text_system().shape_line(
                text.clone().into(),
                px(CODE_SIZE),
                &runs(
                    &metrics.mono,
                    text.len(),
                    colour(tone),
                    &[],
                    0,
                    colour(tone),
                ),
                None,
            )
        });
        let x = f32::from(self.bounds.left()) + x + (MARK_W - f32::from(shaped.width)) / 2.;
        self.paint_text_at(&shaped, (x, y), LINE_H as f32, window, cx);
    }

    fn rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        tone: impl Into<gpui::Background>,
        window: &mut Window,
    ) {
        let left = f32::from(self.bounds.left());
        window.paint_quad(fill(
            Bounds::new(point(px(left + x), px(y)), size(px(w), px(h))),
            tone,
        ));
    }

    /// The empty half of a split row: the mockup's hatch.
    fn hatch(&self, x: f32, y: f32, w: f32, window: &mut Window) {
        self.rect(
            x,
            y,
            w,
            LINE_H as f32,
            colour(theme::diff_hatch_ground()),
            window,
        );
        self.rect(
            x,
            y,
            w,
            LINE_H as f32,
            pattern_slash(colour(theme::diff_hatch_stripe()), HATCH, HATCH),
            window,
        );
    }

    fn shape_label(&mut self, label: &'static str, window: &Window) -> ShapedLine {
        let metrics = self.metrics;
        let (font, color) = match label {
            "Discard hunk" => (&metrics.ui, colour(theme::danger())),
            _ => (&metrics.ui_bold, colour(theme::accent())),
        };
        self.caches.shape.get(Key::Label(label), || {
            window.text_system().shape_line(
                label.into(),
                px(UI_SIZE),
                &runs(
                    font,
                    label.len(),
                    color.opacity(theme::DISABLED_OPACITY),
                    &[],
                    0,
                    color,
                ),
                None,
            )
        })
    }

    /// The hunk header strip with its top at `band_y`: the range, and the write controls drawn
    /// dimmed (they do not exist yet).
    fn paint_strip(
        &mut self,
        hunk: usize,
        band_y: f32,
        vw: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let strip_h = HEADER_H as f32;
        self.rect(
            0.,
            band_y,
            vw,
            strip_h,
            colour(theme::diff_hunk_header()),
            window,
        );
        self.rect(0., band_y, vw, 1., colour(theme::border()), window);
        self.rect(
            0.,
            band_y + strip_h - 1.,
            vw,
            1.,
            colour(theme::border()),
            window,
        );
        let diff = self.diff;
        if let Some(h) = diff.hunks().get(hunk) {
            let range =
                self.shape_small(Key::Range(hunk as u32), || h.header().to_string(), window);
            let x = f32::from(self.bounds.left()) + 14.;
            self.paint_text_at(&range, (x, band_y), strip_h, window, cx);
        }
        if !self.controls {
            return;
        }
        self.controls_drawn += 1;
        // Right to left: "Stage hunk" (outlined), then "Discard hunk".
        let right = vw - TRACK_ROOM - 10.;
        let stage = self.shape_label("Stage hunk", window);
        let stage_w = f32::from(stage.width) + 18. + 2.;
        let stage_x = right - stage_w;
        let accent = colour(theme::accent()).opacity(theme::DISABLED_OPACITY);
        let left = f32::from(self.bounds.left());
        window.paint_quad(quad(
            Bounds::new(
                point(px(left + stage_x), px(band_y + 5.)),
                size(px(stage_w), px(24.)),
            ),
            Corners::all(px(5.)),
            gpui::transparent_black(),
            px(1.),
            accent,
            gpui::BorderStyle::default(),
        ));
        self.paint_text_at(&stage, (left + stage_x + 10., band_y + 5.), 24., window, cx);
        let discard = self.shape_label("Discard hunk", window);
        let discard_x = stage_x - 4. - f32::from(discard.width) - 16.;
        self.paint_text_at(
            &discard,
            (left + discard_x + 8., band_y + 5.),
            24.,
            window,
            cx,
        );
    }

    /// The dimmed pick box of the mockup, shown on the row under the pointer; it does nothing.
    fn paint_pick_control(&mut self, x: f32, y: f32, window: &mut Window) {
        if !self.controls {
            return;
        }
        self.controls_drawn += 1;
        let left = f32::from(self.bounds.left());
        let accent = colour(theme::accent()).opacity(theme::DISABLED_OPACITY);
        window.paint_quad(quad(
            Bounds::new(point(px(left + x), px(y + 2.)), size(px(16.), px(16.))),
            Corners::all(px(4.)),
            colour(theme::centre()).opacity(theme::DISABLED_OPACITY),
            px(1.),
            accent,
            gpui::BorderStyle::default(),
        ));
        window.paint_quad(fill(
            Bounds::new(point(px(left + x + 4.), px(y + 9.)), size(px(8.), px(2.))),
            accent,
        ));
        window.paint_quad(fill(
            Bounds::new(point(px(left + x + 7.), px(y + 6.)), size(px(2.), px(8.))),
            accent,
        ));
    }

    fn note_text(&self, painted: &mut PaintedRow, slot: usize, shaped: &ShapedLine) {
        if self.record {
            painted.texts[slot] = Some(shaped.text.clone());
        }
    }

    fn note_marks(&self, painted: &mut PaintedRow, text: usize, marks: Marks<'_>) {
        if self.record {
            marks.each(|range, kind| {
                painted.marks.push(PaintedMark {
                    text,
                    range: range.clone(),
                    kind,
                })
            });
        }
    }
}

/// The colours of a row's gutters and body.
struct Look {
    background: Rgba,
    gutter: Rgba,
    mark: (char, Rgba),
}

fn removed_look() -> Look {
    Look {
        background: theme::diff_removed(),
        gutter: theme::diff_removed_gutter(),
        mark: ('\u{2212}', theme::danger()),
    }
}

fn added_look() -> Look {
    Look {
        background: theme::diff_added(),
        gutter: theme::diff_added_gutter(),
        mark: ('+', theme::diff_added_mark()),
    }
}

fn merged_look() -> Look {
    Look {
        background: theme::diff_changed(),
        gutter: theme::diff_changed_gutter(),
        mark: ('~', theme::diff_changed_mark()),
    }
}

fn paint(state: &BodyState, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let mut guard = state.inner.borrow_mut();
    let inner = &mut *guard;
    window.paint_quad(fill(bounds, colour(theme::centre())));
    let record = state.record.get();
    if record {
        inner.painted.rows.clear();
        inner.painted.layout = None;
        inner.painted.sticky = None;
        inner.painted.longest_shaped_bytes = 0;
        inner.painted.shaped = 0;
        inner.painted.write_controls = 0;
    }
    let Inner {
        text,
        current,
        caches,
        metrics,
        words,
        painted,
        observed,
        ..
    } = inner;
    let (Some(text), Some(metrics), Some(map)) = (text.as_ref(), metrics.as_ref(), current.clone())
    else {
        return;
    };
    caches.begin_frame();
    let top = state.scroll.top();
    let left = state.scroll.left() as f32;
    let (vw, vh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let layout = map.layout();
    let mut frame = Frame {
        old: text.old(),
        new: text.new_bytes(),
        diff: map.diff(),
        caches,
        metrics,
        hover: state.hover.get(),
        bounds,
        left,
        words: *words || layout == Layout::Inline,
        record,
        controls: state.controls.get(),
        controls_drawn: 0,
        widest_seen: 0.,
        longest_bytes: 0,
    };
    let range = map.visible(top, f64::from(vh));
    let sticky = map.sticky(top);
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for row in range {
            let Some(content) = map.row(row) else {
                continue;
            };
            let row_top = (map.row_top(row) - top) as f32;
            let y = f32::from(bounds.top()) + row_top;
            let height = map.row_height(row) as f32;
            let mut painted_row = match content {
                Row::Header(hunk) => {
                    // The gap above the strip shows the pane.
                    let band = y + (height - HEADER_H as f32);
                    frame.paint_strip(hunk, band, vw, window, cx);
                    blank_row(row, PaintedKind::Header)
                }
                content if layout == Layout::Split => {
                    paint_split_row(&mut frame, row, content, y, vw, window, cx)
                }
                content => paint_single_row(&mut frame, row, content, y, vw, window, cx),
            };
            if record {
                painted_row.top = row_top;
                painted_row.height = height;
                painted.rows.push(painted_row);
            }
        }
        if let Some(pin) = sticky {
            let y = f32::from(bounds.top()) + pin.y as f32;
            frame.paint_strip(pin.hunk, y, vw, window, cx);
        }
    });
    state.sticky.set(sticky.map(|pin| (pin.hunk, pin.y as f32)));
    let (seen, longest, drawn) = (frame.widest_seen, frame.longest_bytes, frame.controls_drawn);
    if record {
        painted.layout = Some(layout);
        painted.sticky = sticky.map(|pin| PaintedSticky {
            hunk: pin.hunk,
            y: pin.y as f32,
        });
        painted.longest_shaped_bytes = longest;
        painted.shaped = caches.shape.misses;
        painted.text_scroll_left = left;
        painted.write_controls = drawn;
    }
    caches.end_frame();
    if record {
        painted.cache_len = caches.len();
        painted.cache_used = caches.used();
    }
    if seen > *observed + 0.5 {
        *observed = seen;
        // The horizontal scroll needs this width: draw once more.
        window.request_animation_frame();
    }
}

fn blank_row(row: u32, kind: PaintedKind) -> PaintedRow {
    PaintedRow {
        row,
        top: 0.,
        height: 0.,
        kind,
        old: None,
        new: None,
        texts: [None, None],
        marks: Vec::new(),
    }
}

/// A row of the unified or the inline layout: one text, gutters 48 | 48 | 22.
fn paint_single_row(
    frame: &mut Frame<'_>,
    row: u32,
    content: Row,
    y: f32,
    vw: f32,
    window: &mut Window,
    cx: &mut App,
) -> PaintedRow {
    let (kind, look) = match content {
        Row::Context { .. } => (PaintedKind::Context, None),
        Row::Removed { .. } => (PaintedKind::Removed, Some(removed_look())),
        Row::Added { .. } => (PaintedKind::Added, Some(added_look())),
        _ => (PaintedKind::Merged, Some(merged_look())),
    };
    if let Some(look) = &look {
        frame.rect(0., y, vw, LINE_H as f32, colour(look.background), window);
        frame.rect(
            0.,
            y,
            2. * NUM_W,
            LINE_H as f32,
            colour(look.gutter),
            window,
        );
    }
    if let Some(n) = content.old() {
        frame.paint_number(n + 1, NUM_W, y, window, cx);
    }
    if let Some(n) = content.new() {
        frame.paint_number(n + 1, 2. * NUM_W, y, window, cx);
    }
    if let Some(look) = &look {
        frame.paint_mark(look.mark.0, 2. * NUM_W, y, look.mark.1, window, cx);
    }
    let mut painted = blank_row(row, kind);
    painted.old = content.old().map(|n| n + 1);
    painted.new = content.new().map(|n| n + 1);
    let pane = vw - UNIFIED_TEXT_X;
    match content {
        Row::Pair { old, new } => {
            let pair = LinePair { old, new };
            if let Some(inline) = frame.inline_text(pair) {
                let shaped = frame.shape_inline(pair, &inline, window);
                let marks = Marks::Mixed(&inline.marks);
                frame.paint_pane_text(&shaped, marks, UNIFIED_TEXT_X, pane, y, window, cx);
                frame.note_text(&mut painted, 0, &shaped);
                frame.note_marks(&mut painted, 0, marks);
            }
        }
        content => {
            let (side, index) = match content {
                Row::Removed { old } => (Side::Old, old),
                Row::Added { new } | Row::Context { new, .. } => (Side::New, new),
                _ => (Side::New, 0),
            };
            let pair_marks = if frame.words {
                frame.pair_of(content).and_then(|pair| frame.marks_of(pair))
            } else {
                None
            };
            let marks = match (&pair_marks, side) {
                (Some(m), Side::Old) => Marks::Same(&m.old, MarkKind::Removed),
                (Some(m), Side::New) => Marks::Same(&m.new, MarkKind::Added),
                (None, _) => Marks::None,
            };
            if let Some(shaped) = frame.shape_line(side, index, window) {
                frame.paint_pane_text(&shaped, marks, UNIFIED_TEXT_X, pane, y, window, cx);
                frame.note_text(&mut painted, 0, &shaped);
                frame.note_marks(&mut painted, 0, marks);
            }
        }
    }
    if changed_row(kind) && frame.hover.is_some_and(|(hovered, _)| hovered == row) {
        frame.paint_pick_control(4., y, window);
    }
    painted
}

/// A row of the split layout: two halves, each 48 | 22 | text.
fn paint_split_row(
    frame: &mut Frame<'_>,
    row: u32,
    content: Row,
    y: f32,
    vw: f32,
    window: &mut Window,
    cx: &mut App,
) -> PaintedRow {
    let (kind, old, new) = match content {
        Row::Context { old, new } => (PaintedKind::Context, Some(old), Some(new)),
        Row::Pair { old, new } => (PaintedKind::Paired, Some(old), Some(new)),
        Row::Change { old, new } => (PaintedKind::Changed, old, new),
        Row::Removed { old } => (PaintedKind::Changed, Some(old), None),
        Row::Added { new } => (PaintedKind::Changed, None, Some(new)),
        Row::Header(_) => (PaintedKind::Header, None, None),
    };
    let half = (vw / 2.).floor();
    let mut painted = blank_row(row, kind);
    painted.old = old.map(|n| n + 1);
    painted.new = new.map(|n| n + 1);
    let pair_marks = match content {
        Row::Pair { old, new } if frame.words => frame.marks_of(LinePair { old, new }),
        _ => None,
    };
    for (slot, (side, index, x0, width)) in [
        (Side::Old, old, 0., half),
        (Side::New, new, half, vw - half),
    ]
    .into_iter()
    .enumerate()
    {
        let look = match (kind, side) {
            (PaintedKind::Context, _) => None,
            (_, Side::Old) => Some(removed_look()),
            (_, Side::New) => Some(added_look()),
        };
        let Some(index) = index else {
            // The shorter side of a change block: the hatch.
            frame.hatch(x0, y, width, window);
            if slot == 1 {
                frame.rect(x0, y, 1., LINE_H as f32, colour(theme::border()), window);
            }
            continue;
        };
        if let Some(look) = &look {
            frame.rect(x0, y, width, LINE_H as f32, colour(look.background), window);
            frame.rect(x0, y, NUM_W, LINE_H as f32, colour(look.gutter), window);
        }
        if slot == 1 {
            frame.rect(x0, y, 1., LINE_H as f32, colour(theme::border()), window);
        }
        frame.paint_number(index + 1, x0 + NUM_W, y, window, cx);
        if let Some(look) = &look {
            frame.paint_mark(look.mark.0, x0 + NUM_W, y, look.mark.1, window, cx);
        }
        let marks = match (&pair_marks, side) {
            (Some(m), Side::Old) => Marks::Same(&m.old, MarkKind::Removed),
            (Some(m), Side::New) => Marks::Same(&m.new, MarkKind::Added),
            (None, _) => Marks::None,
        };
        if let Some(shaped) = frame.shape_line(side, index, window) {
            frame.paint_pane_text(
                &shaped,
                marks,
                x0 + SPLIT_TEXT_X,
                width - SPLIT_TEXT_X,
                y,
                window,
                cx,
            );
            frame.note_text(&mut painted, slot, &shaped);
            frame.note_marks(&mut painted, slot, marks);
        }
        if changed_row(kind)
            && frame
                .hover
                .is_some_and(|(hovered, right)| hovered == row && right == (slot == 1))
        {
            frame.paint_pick_control(x0 + 4., y, window);
        }
    }
    painted
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::diff::DiffOptions;

    /// A diff with as many hunks as the body builds in the background: one change in every
    /// other line, no context.
    fn many_hunks() -> TextDiff {
        let old: String = (0..2 * FOREGROUND_BUILD_HUNKS)
            .map(|i| format!("line {i}\n"))
            .collect();
        let new: String = (0..2 * FOREGROUND_BUILD_HUNKS)
            .map(|i| {
                if i % 2 == 0 {
                    format!("changed {i}\n")
                } else {
                    format!("line {i}\n")
                }
            })
            .collect();
        TextDiff::compute(
            Some(old.into_bytes()),
            Some(new.into_bytes()),
            DiffOptions {
                context: Context::Lines(0),
                ignore_whitespace: false,
            },
        )
        .unwrap()
    }

    fn state(text: &TextDiff) -> BodyState {
        let state = BodyState::new(Layout::Unified, false);
        state.set_text(Some(text.clone()), None);
        state
    }

    fn job(request: Request) -> BuildJob {
        match request {
            Request::Build(job) => job,
            Request::Ready => panic!("expected a build, the layout was ready"),
            Request::Waiting => panic!("expected a build, one was under way"),
        }
    }

    #[test]
    fn a_layout_built_for_the_old_context_is_dropped_when_the_context_changes() {
        let text = many_hunks();
        let state = state(&text);
        let stale = job(state.request(Layout::Split));
        // The context changes while the build is under way.
        state.set_context(text.with_context(Context::Lines(0)));
        assert!(!state.is_building());
        let (generation, map) = stale.run();
        assert!(!state.install(generation, map), "the old result is dropped");
        assert_eq!(state.shown_layout(), None);
        // The layout is asked for again, for the new context.
        assert!(matches!(state.request(Layout::Split), Request::Build(_)));
    }

    #[test]
    fn a_build_that_is_under_way_is_not_started_twice_whatever_was_asked_meanwhile() {
        let text = many_hunks();
        let state = state(&text);
        let split = job(state.request(Layout::Split));
        let inline = job(state.request(Layout::Inline));
        // Back to the first: it is still being built.
        assert!(matches!(state.request(Layout::Split), Request::Waiting));
        assert!(matches!(state.request(Layout::Inline), Request::Waiting));
        // The inline layout arrives: the split one is still being built.
        let (generation, map) = inline.run();
        assert!(state.install(generation, map));
        assert!(state.is_building());
        assert!(matches!(state.request(Layout::Split), Request::Waiting));
        let (generation, map) = split.run();
        assert!(state.install(generation, map));
        assert!(!state.is_building());
        // Both are kept: asking again installs at once.
        assert!(matches!(state.request(Layout::Split), Request::Ready));
    }
}
