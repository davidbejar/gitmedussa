//! The body of the diff: the rows of one layout, painted by one canvas.
//!
//! Only the rows in view are laid out and painted, whatever the size of the diff: the row map
//! ([`super::rows`]) says which rows a scroll position shows, the engine hands out those rows
//! alone, and the text of a line is shaped once into a small cache that is bounded by the rows in
//! view. Nothing a frame does is proportional to the number of rows or to the length of a line
//! (a line is cut at [`MAX_LINE_BYTES`]).
//!
//! This is the one piece of the view that paints with quads and shaped text instead of elements.
//! GPUI's test platform cannot see pixels, so what is painted is read back in two ways: the quads
//! of the frame (`Window::painted_quads`) and [`PaintedBody`], which every frame refills with the
//! rows it laid out and the texts it shaped.

use super::display::{display_line, truncation_marker, NO_NEWLINE_MARKER};
use super::model::{Side, TextDiff};
use super::rows::{anchor_of, row_of, Layout, RowMap, HEADER_H, LINE_H};
use super::scroll::ScrollState;
use crate::theme;
use gitmedussa_core::diff::{Line, LineEnding, SplitRow, UnifiedRow};
use gpui::{
    canvas, fill, point, px, quad, size, App, Bounds, ContentMask, Corners, Font, FontWeight, Hsla,
    Pixels, Rgba, ShapedLine, SharedString, Styled, TextAlign, TextRun, Window,
};
use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// What kind of row was painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintedKind {
    /// A hunk header.
    Header,
    /// An unchanged line.
    Context,
    /// A removed line (unified).
    Removed,
    /// An added line (unified).
    Added,
    /// A changed row of the split layout: a removed line, an added line, or both.
    Changed,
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
    /// The text that was shaped: in the unified layout, the one text in `[0]`; in the split
    /// layout, the old side in `[0]` and the new side in `[1]`.
    pub texts: [Option<SharedString>; 2],
}

/// What the last frame laid out and painted: refilled every frame into one reused buffer, so it
/// costs nothing proportional to the document. For tests and for debugging.
#[derive(Clone, Debug, Default)]
pub struct PaintedBody {
    /// The layout painted; `None` before the first frame with a text diff.
    pub layout: Option<Layout>,
    /// The visible rows, top to bottom.
    pub rows: Vec<PaintedRow>,
    /// The longest text handed to the text system for the visible rows, in bytes.
    pub longest_shaped_bytes: usize,
    /// How many texts were shaped (cache misses) in this frame.
    pub shaped: usize,
    /// The shaped texts the cache holds after this frame.
    pub cache_len: usize,
    /// How far the text of the rows was scrolled to the left, in pixels: one value for both
    /// sides of a split row.
    pub text_scroll_left: f32,
}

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
/// Where text starts in the unified layout.
const UNIFIED_TEXT_X: f32 = 2. * NUM_W + MARK_W;
/// Where text starts in a half of the split layout.
const SPLIT_TEXT_X: f32 = NUM_W + MARK_W;
/// The width of the scrollbars' tracks, kept clear of the hunk header's buttons.
const TRACK_ROOM: f32 = 14.;

/// What a text in the cache is, so that one text is shaped once for every frame that shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    /// A line of one side's file, by index.
    Line(Side, u32),
    /// A line number (1-based).
    Number(u32),
    /// The `@@ -a,b +c,d @@` text of a hunk.
    Range(u32),
    /// The mark of a removed or added line.
    Mark(char),
    /// A fixed label of the hunk header.
    Label(&'static str),
}

/// Shaped texts, bounded by what the frames show.
#[derive(Default)]
struct ShapeCache {
    map: HashMap<Key, (ShapedLine, u64)>,
    frame: u64,
    used: usize,
    shaped: usize,
}

impl ShapeCache {
    fn begin_frame(&mut self) {
        self.frame += 1;
        self.used = 0;
        self.shaped = 0;
    }

    fn get(&mut self, key: Key, make: impl FnOnce() -> ShapedLine) -> ShapedLine {
        if let Some((shaped, frame)) = self.map.get_mut(&key) {
            if *frame != self.frame {
                *frame = self.frame;
                self.used += 1;
            }
            return shaped.clone();
        }
        let shaped = make();
        self.shaped += 1;
        self.used += 1;
        self.map.insert(key, (shaped.clone(), self.frame));
        shaped
    }

    /// Drops what this frame did not use when the cache holds more than twice what it did use
    /// (the frame before stays, so scrolling back and forth costs nothing).
    fn end_frame(&mut self) {
        if self.map.len() > 2 * self.used + 64 {
            let frame = self.frame;
            self.map.retain(|_, (_, seen)| *seen == frame);
        }
    }

    fn clear(&mut self) {
        self.map.clear();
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

struct Inner {
    text: Option<TextDiff>,
    layout: Layout,
    maps: [Option<Rc<RowMap>>; 2],
    cache: ShapeCache,
    metrics: Option<Metrics>,
    /// The widest shaped text so far, in pixels; widens the horizontal scroll when a line turns
    /// out wider than its byte count suggested (tabs, a marker).
    observed: f32,
    painted: PaintedBody,
}

/// Everything the body shares between the view, the painting and the scrollbars.
pub(super) struct BodyState {
    pub(super) scroll: Rc<ScrollState>,
    /// The row under the pointer and whether the pointer is in the right half.
    hover: Cell<Option<(u32, bool)>>,
    /// The top left of the body in the window, as the last frame placed it.
    origin: Cell<(f32, f32)>,
    inner: RefCell<Inner>,
}

fn map_index(layout: Layout) -> usize {
    match layout {
        Layout::Unified => 0,
        Layout::Split => 1,
    }
}

fn changed_row(kind: PaintedKind) -> bool {
    matches!(
        kind,
        PaintedKind::Removed | PaintedKind::Added | PaintedKind::Changed
    )
}

impl BodyState {
    pub(super) fn new(layout: Layout) -> BodyState {
        BodyState {
            scroll: Rc::default(),
            hover: Cell::new(None),
            origin: Cell::new((0., 0.)),
            inner: RefCell::new(Inner {
                text: None,
                layout,
                maps: [None, None],
                cache: ShapeCache::default(),
                metrics: None,
                observed: 0.,
                painted: PaintedBody::default(),
            }),
        }
    }

    /// Shows `text` (or nothing): the maps, the cache and the scroll position start over.
    pub(super) fn set_text(&self, text: Option<TextDiff>) {
        let mut inner = self.inner.borrow_mut();
        inner.text = text;
        inner.maps = [None, None];
        inner.cache.clear();
        inner.observed = 0.;
        inner.painted = PaintedBody::default();
        self.scroll.force_top(0.);
        self.scroll.set_left(0.);
        self.hover.set(None);
    }

    pub(super) fn layout(&self) -> Layout {
        self.inner.borrow().layout
    }

    /// The row map of `layout`, built on first use.
    fn map(inner: &mut Inner, layout: Layout) -> Option<Rc<RowMap>> {
        let slot = map_index(layout);
        if inner.maps[slot].is_none() {
            let text = inner.text.as_ref()?;
            let gap = text.options().context != gitmedussa_core::diff::Context::WholeFile;
            inner.maps[slot] = Some(Rc::new(RowMap::new(text.diff(), layout, gap)));
        }
        inner.maps[slot].clone()
    }

    pub(super) fn row_count(&self) -> u32 {
        let mut inner = self.inner.borrow_mut();
        let layout = inner.layout;
        Self::map(&mut inner, layout).map_or(0, |m| m.row_count())
    }

    /// Scrolls so that `row` is the first row shown.
    pub(super) fn scroll_to_row(&self, row: u32) {
        let mut inner = self.inner.borrow_mut();
        let layout = inner.layout;
        if let Some(map) = Self::map(&mut inner, layout) {
            self.scroll
                .force_top(map.row_top(row.min(map.row_count().saturating_sub(1))));
        }
    }

    /// Changes the layout, keeping the line that is at the top of the view at the top.
    pub(super) fn switch_layout(&self, to: Layout) {
        let mut inner = self.inner.borrow_mut();
        let from = inner.layout;
        if from == to {
            return;
        }
        inner.layout = to;
        let (Some(old_map), Some(new_map)) =
            (Self::map(&mut inner, from), Self::map(&mut inner, to))
        else {
            return;
        };
        let Some(text) = inner.text.as_ref() else {
            return;
        };
        let top = self.scroll.top();
        let row = old_map.row_at(top);
        let into = (top - old_map.row_top(row)).max(0.);
        let target = anchor_of(text.diff(), &old_map, row)
            .map_or(0, |anchor| row_of(text.diff(), &new_map, anchor));
        let into = into.min((new_map.row_height(target) - 1.).max(0.));
        self.scroll.force_top(new_map.row_top(target) + into);
        self.hover.set(None);
    }

    /// The row under a point `y` pixels below the top of the body, if there is one.
    pub(super) fn row_at(&self, y: f32) -> Option<u32> {
        let mut inner = self.inner.borrow_mut();
        let layout = inner.layout;
        let map = Self::map(&mut inner, layout)?;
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
        move |bounds, window, _cx| prepaint(&measure, bounds, window),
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
        Layout::Unified => viewport_w - UNIFIED_TEXT_X,
        Layout::Split => (viewport_w / 2.).floor() - SPLIT_TEXT_X,
    }
}

fn prepaint(state: &BodyState, bounds: Bounds<Pixels>, window: &mut Window) {
    let mut inner = state.inner.borrow_mut();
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
    let layout = inner.layout;
    let Some(map) = BodyState::map(&mut inner, layout) else {
        state.scroll.set_extent(viewport, 0., 0.);
        return;
    };
    let cell = inner.metrics.as_ref().map_or(7.5, |m| m.cell);
    let widest = inner
        .text
        .as_ref()
        .map_or(0., |t| t.widest_line_bytes() as f32 * cell);
    let content_w = widest.max(inner.observed) + TEXT_PAD_RIGHT;
    let max_left = f64::from(content_w - text_pane(layout, viewport.0));
    let max_top = map.content_height() - f64::from(viewport.1);
    state.scroll.set_pane(text_pane(layout, viewport.0));
    state.scroll.set_extent(viewport, max_top, max_left);
}

/// The runs of one shaped text: `text_len` bytes in `colour`, then the markers in the muted one.
fn runs(font: &Font, text_len: usize, colour: Hsla, tail_len: usize, tail: Hsla) -> Vec<TextRun> {
    let run = |len: usize, color: Hsla| TextRun {
        len,
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let mut out = Vec::with_capacity(2);
    if text_len > 0 || tail_len == 0 {
        out.push(run(text_len, colour));
    }
    if tail_len > 0 {
        out.push(run(tail_len, tail));
    }
    out
}

/// What a frame needs to paint one row.
struct Frame<'a> {
    text: &'a TextDiff,
    cache: &'a mut ShapeCache,
    metrics: &'a Metrics,
    hover: Option<(u32, bool)>,
    /// The body in the window.
    bounds: Bounds<Pixels>,
    /// How far the text is scrolled to the left.
    left: f32,
    /// Observed widths, for the horizontal scroll.
    widest_seen: f32,
    longest_bytes: usize,
}

impl Frame<'_> {
    fn shape_small(&mut self, key: Key, text: String, window: &Window) -> ShapedLine {
        let metrics = self.metrics;
        self.cache.get(key, || {
            let len = text.len();
            window.text_system().shape_line(
                text.into(),
                px(SMALL_SIZE),
                &runs(
                    &metrics.mono,
                    len,
                    colour(theme::muted()),
                    0,
                    colour(theme::muted()),
                ),
                None,
            )
        })
    }

    /// The shaped text of one line of a file, with its markers.
    fn shape_line(
        &mut self,
        side: Side,
        index: u32,
        line: Line<'_>,
        window: &Window,
    ) -> ShapedLine {
        let metrics = self.metrics;
        self.cache.get(Key::Line(side, index), || {
            let shown = display_line(line.text);
            let mut text = shown.text;
            let text_len = text.len();
            if shown.omitted > 0 {
                text.push_str("  ");
                text.push_str(&truncation_marker(shown.omitted));
            }
            if line.ending == LineEnding::None {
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
                    tail,
                    colour(theme::muted()),
                ),
                None,
            )
        })
    }

    fn shape_label(&mut self, label: &'static str, window: &Window) -> ShapedLine {
        let metrics = self.metrics;
        let (font, color) = match label {
            "Discard hunk" => (&metrics.ui, colour(theme::danger())),
            _ => (&metrics.ui_bold, colour(theme::accent())),
        };
        self.cache.get(Key::Label(label), || {
            window.text_system().shape_line(
                label.into(),
                px(UI_SIZE),
                &runs(
                    font,
                    label.len(),
                    color.opacity(theme::DISABLED_OPACITY),
                    0,
                    color,
                ),
                None,
            )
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
    /// `pane_w` wide, scrolled by the frame's offset, and notes how wide it is.
    #[allow(clippy::too_many_arguments)]
    fn paint_pane_text(
        &mut self,
        shaped: &ShapedLine,
        x0: f32,
        pane_w: f32,
        y: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.widest_seen = self.widest_seen.max(f32::from(shaped.width));
        self.longest_bytes = self.longest_bytes.max(shaped.text.len());
        let left = f32::from(self.bounds.left());
        let mask = ContentMask {
            bounds: Bounds::new(
                point(px(left + x0), px(y)),
                size(px(pane_w.max(0.)), px(LINE_H as f32)),
            ),
        };
        let origin = (left + x0 - self.left, y);
        window.with_content_mask(Some(mask), |window| {
            self.paint_text_at(shaped, origin, LINE_H as f32, window, cx)
        });
    }

    fn paint_number(&mut self, n: u32, right: f32, y: f32, window: &mut Window, cx: &mut App) {
        let shaped = self.shape_small(Key::Number(n), n.to_string(), window);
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
        let shaped = self.cache.get(Key::Mark(mark), || {
            let text = mark.to_string();
            window.text_system().shape_line(
                text.clone().into(),
                px(CODE_SIZE),
                &runs(&metrics.mono, text.len(), colour(tone), 0, colour(tone)),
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
}

/// The colours of a row's two gutters and its body.
struct Look {
    background: Rgba,
    gutter: Rgba,
    mark: Option<(char, Rgba)>,
}

fn look_of(kind: PaintedKind, removed_side: bool) -> Option<Look> {
    match kind {
        PaintedKind::Removed => Some(Look {
            background: theme::diff_removed(),
            gutter: theme::diff_removed_gutter(),
            mark: Some(('\u{2212}', theme::danger())),
        }),
        PaintedKind::Added => Some(Look {
            background: theme::diff_added(),
            gutter: theme::diff_added_gutter(),
            mark: Some(('+', theme::diff_added_mark())),
        }),
        PaintedKind::Changed if removed_side => look_of(PaintedKind::Removed, true),
        PaintedKind::Changed => look_of(PaintedKind::Added, false),
        PaintedKind::Context | PaintedKind::Header => None,
    }
}

fn paint(state: &BodyState, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let mut guard = state.inner.borrow_mut();
    let inner = &mut *guard;
    window.paint_quad(fill(bounds, colour(theme::centre())));
    inner.painted.rows.clear();
    inner.painted.layout = None;
    inner.painted.longest_shaped_bytes = 0;
    inner.painted.shaped = 0;
    let layout = inner.layout;
    let (Some(text), Some(metrics)) = (inner.text.as_ref(), inner.metrics.as_ref()) else {
        inner.painted.cache_len = inner.cache.map.len();
        return;
    };
    let slot = map_index(layout);
    let Some(map) = inner.maps[slot].clone() else {
        return;
    };
    inner.cache.begin_frame();
    let top = state.scroll.top();
    let left = state.scroll.left() as f32;
    let (vw, vh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let mut frame = Frame {
        text,
        cache: &mut inner.cache,
        metrics,
        hover: state.hover.get(),
        bounds,
        left,
        widest_seen: 0.,
        longest_bytes: 0,
    };
    let range = map.visible(top, f64::from(vh));
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for row in range {
            let row_top = (map.row_top(row) - top) as f32;
            let y = f32::from(bounds.top()) + row_top;
            let height = map.row_height(row) as f32;
            let painted = match layout {
                Layout::Unified => {
                    paint_unified_row(&mut frame, &map, row, y, height, vw, window, cx)
                }
                Layout::Split => paint_split_row(&mut frame, &map, row, y, height, vw, window, cx),
            };
            if let Some(mut painted) = painted {
                painted.top = row_top;
                painted.height = height;
                inner.painted.rows.push(painted);
            }
        }
    });
    let (seen, longest) = (frame.widest_seen, frame.longest_bytes);
    inner.painted.layout = Some(layout);
    inner.painted.longest_shaped_bytes = longest;
    inner.painted.shaped = inner.cache.shaped;
    inner.painted.text_scroll_left = left;
    inner.cache.end_frame();
    inner.painted.cache_len = inner.cache.map.len();
    if seen > inner.observed + 0.5 {
        inner.observed = seen;
        // The horizontal scroll needs this width: draw once more.
        cx.notify(window.current_view());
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
    }
}

/// The hunk header: a strip with the range, and the write controls drawn dimmed (they do not
/// exist yet).
#[allow(clippy::too_many_arguments)]
fn paint_header(
    frame: &mut Frame<'_>,
    hunk: usize,
    y: f32,
    height: f32,
    vw: f32,
    window: &mut Window,
    cx: &mut App,
) {
    // The gap above the strip shows the pane.
    let band_y = y + (height - HEADER_H as f32);
    let strip_h = HEADER_H as f32;
    frame.rect(
        0.,
        band_y,
        vw,
        strip_h,
        colour(theme::diff_hunk_header()),
        window,
    );
    frame.rect(0., band_y, vw, 1., colour(theme::border()), window);
    frame.rect(
        0.,
        band_y + strip_h - 1.,
        vw,
        1.,
        colour(theme::border()),
        window,
    );
    if let Some(h) = frame.text.diff().hunks().get(hunk) {
        let range = frame.shape_small(Key::Range(hunk as u32), h.header().to_string(), window);
        let x = f32::from(frame.bounds.left()) + 14.;
        frame.paint_text_at(&range, (x, band_y), strip_h, window, cx);
    }
    // Right to left: "Stage hunk" (outlined), then "Discard hunk".
    let right = vw - TRACK_ROOM - 10.;
    let stage = frame.shape_label("Stage hunk", window);
    let stage_w = f32::from(stage.width) + 18. + 2.;
    let stage_x = right - stage_w;
    let accent = colour(theme::accent()).opacity(theme::DISABLED_OPACITY);
    let left = f32::from(frame.bounds.left());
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
    frame.paint_text_at(&stage, (left + stage_x + 10., band_y + 5.), 24., window, cx);
    let discard = frame.shape_label("Discard hunk", window);
    let discard_x = stage_x - 4. - f32::from(discard.width) - 16.;
    frame.paint_text_at(
        &discard,
        (left + discard_x + 8., band_y + 5.),
        24.,
        window,
        cx,
    );
}

/// The dimmed pick box of the mockup, shown on the row under the pointer; it does nothing.
fn paint_pick_control(frame: &Frame<'_>, x: f32, y: f32, window: &mut Window) {
    let left = f32::from(frame.bounds.left());
    let accent = colour(theme::accent()).opacity(theme::DISABLED_OPACITY);
    window.paint_quad(quad(
        Bounds::new(point(px(left + x), px(y + 2.)), size(px(16.), px(16.))),
        Corners::all(px(4.)),
        colour(theme::centre()).opacity(theme::DISABLED_OPACITY),
        px(1.),
        accent,
        gpui::BorderStyle::default(),
    ));
    // The plus.
    window.paint_quad(fill(
        Bounds::new(point(px(left + x + 4.), px(y + 9.)), size(px(8.), px(2.))),
        accent,
    ));
    window.paint_quad(fill(
        Bounds::new(point(px(left + x + 7.), px(y + 6.)), size(px(2.), px(8.))),
        accent,
    ));
}

#[allow(clippy::too_many_arguments)]
fn paint_unified_row(
    frame: &mut Frame<'_>,
    map: &RowMap,
    row: u32,
    y: f32,
    height: f32,
    vw: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<PaintedRow> {
    let diff = frame.text.diff();
    let (kind, old, new, side, index) = match diff.unified_row(row)? {
        UnifiedRow::Header(hunk) => {
            paint_header(frame, hunk, y, height, vw, window, cx);
            return Some(blank_row(row, PaintedKind::Header));
        }
        UnifiedRow::Context { old, new } => {
            (PaintedKind::Context, Some(old), Some(new), Side::New, new)
        }
        UnifiedRow::Removed { old } => (PaintedKind::Removed, Some(old), None, Side::Old, old),
        UnifiedRow::Added { new } => (PaintedKind::Added, None, Some(new), Side::New, new),
    };
    let _ = map;
    let look = look_of(kind, true);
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
    if let Some(n) = old {
        frame.paint_number(n + 1, NUM_W, y, window, cx);
    }
    if let Some(n) = new {
        frame.paint_number(n + 1, 2. * NUM_W, y, window, cx);
    }
    if let Some((mark, tone)) = look.and_then(|l| l.mark) {
        frame.paint_mark(mark, 2. * NUM_W, y, tone, window, cx);
    }
    let buffer = match side {
        Side::Old => frame.text.old(),
        Side::New => frame.text.new_bytes(),
    };
    let line = match side {
        Side::Old => diff.old_line(buffer, index),
        Side::New => diff.new_line(buffer, index),
    };
    let mut painted = blank_row(row, kind);
    painted.old = old.map(|n| n + 1);
    painted.new = new.map(|n| n + 1);
    if let Some(line) = line {
        let shaped = frame.shape_line(side, index, line, window);
        frame.paint_pane_text(&shaped, UNIFIED_TEXT_X, vw - UNIFIED_TEXT_X, y, window, cx);
        painted.texts[0] = Some(shaped.text.clone());
    }
    if changed_row(kind) && frame.hover.is_some_and(|(hovered, _)| hovered == row) {
        paint_pick_control(frame, 4., y, window);
    }
    Some(painted)
}

#[allow(clippy::too_many_arguments)]
fn paint_split_row(
    frame: &mut Frame<'_>,
    map: &RowMap,
    row: u32,
    y: f32,
    height: f32,
    vw: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<PaintedRow> {
    let diff = frame.text.diff();
    let (kind, old, new) = match diff.split_row(row)? {
        SplitRow::Header(hunk) => {
            paint_header(frame, hunk, y, height, vw, window, cx);
            return Some(blank_row(row, PaintedKind::Header));
        }
        SplitRow::Context { old, new } => (PaintedKind::Context, Some(old), Some(new)),
        SplitRow::Change { old, new } => (PaintedKind::Changed, old, new),
    };
    let _ = map;
    let half = (vw / 2.).floor();
    let mut painted = blank_row(row, kind);
    painted.old = old.map(|n| n + 1);
    painted.new = new.map(|n| n + 1);
    for (slot, (side, index, x0, width)) in [
        (Side::Old, old, 0., half),
        (Side::New, new, half, vw - half),
    ]
    .into_iter()
    .enumerate()
    {
        let removed_side = side == Side::Old;
        let look = look_of(kind, removed_side);
        let Some(index) = index else {
            // The shorter side of a change block: empty.
            frame.rect(
                x0,
                y,
                width,
                LINE_H as f32,
                colour(theme::diff_empty()),
                window,
            );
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
        if let Some((mark, tone)) = look.and_then(|l| l.mark) {
            frame.paint_mark(mark, x0 + NUM_W, y, tone, window, cx);
        }
        let line = match side {
            Side::Old => diff.old_line(frame.text.old(), index),
            Side::New => diff.new_line(frame.text.new_bytes(), index),
        };
        if let Some(line) = line {
            let shaped = frame.shape_line(side, index, line, window);
            frame.paint_pane_text(
                &shaped,
                x0 + SPLIT_TEXT_X,
                width - SPLIT_TEXT_X,
                y,
                window,
                cx,
            );
            painted.texts[slot] = Some(shaped.text.clone());
        }
        if changed_row(kind)
            && frame
                .hover
                .is_some_and(|(hovered, right)| hovered == row && right == (slot == 1))
        {
            paint_pick_control(frame, x0 + 4., y, window);
        }
    }
    Some(painted)
}
