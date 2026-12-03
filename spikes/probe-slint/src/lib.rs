//! gitMedussa UI toolkit probe, Slint candidate. Throwaway spike code: see NOTES.md.
//!
//! The UI and its controller live in this library so the integration test in `tests/` can build
//! the same window on Slint's headless testing backend. Backend and renderer selection and every
//! winit-only hook stay in `main.rs`.

slint::include_modules!();

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::rc::Rc;

use probe_core::diff::{Diff, DiffLineKind};
use probe_core::layout::EdgeKind;
use probe_core::rows::{DateStyle, Row, RowOptions, Rows, AVATAR_PALETTE, GEOMETRY, LANE_PALETTE};
use probe_core::snapshot::{ChipKind, Snapshot};
use slint::{
    Color, ComponentHandle, Model, ModelNotify, ModelRc, ModelTracker, SharedString, VecModel,
};

/// Rows laid out per refill of the model's window cache.
const WINDOW_ROWS: u32 = 160;

fn rgb(c: u32) -> Color {
    Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Builds the eight per-colour SVG path strings of one row, exactly per probe_core's edge kinds
/// (the path logic of `layout()` in the mockup: straight lines and quadratic elbows).
///
/// Edges that lie entirely right of `cull_x` (the visible width of the graph column) are left
/// out: the column clips them anyway, and in topological order a row can carry 150 lanes.
fn lane_paths(row: &Row, out: &mut [String; 8], cull_x: f32) {
    let g = GEOMETRY;
    let lw = g.lane_width as f32;
    let pad = g.pad as f32;
    let h = g.row_height as f32;
    let c = h / 2.0;
    let r = g.elbow_radius as f32;
    let x = |l: u16| pad + l as f32 * lw + lw / 2.0;
    for s in out.iter_mut() {
        s.clear();
    }
    let xn = x(row.node_lane);
    for e in row.edges {
        let s = &mut out[(e.color % 8) as usize];
        let xa = x(e.lane);
        if xa.min(xn) - lw > cull_x {
            continue;
        }
        let _ = match e.kind {
            EdgeKind::Vertical => write!(s, "M{xa} 0V{h}"),
            EdgeKind::TopToNode => write!(s, "M{xn} 0V{c}"),
            EdgeKind::NodeToBottom => write!(s, "M{xn} {c}V{h}"),
            EdgeKind::CurveIn => {
                let dir = if xn > xa { 1.0 } else { -1.0 };
                write!(s, "M{xa} 0V{}Q{xa} {c} {} {c}H{xn}", c - r, xa + dir * r)
            }
            EdgeKind::CurveOut => {
                let dir = if xa > xn { 1.0 } else { -1.0 };
                write!(s, "M{xn} {c}H{}Q{xa} {c} {xa} {}V{h}", xa - dir * r, c + r)
            }
        };
    }
}

fn chip_kind(k: ChipKind) -> i32 {
    match k {
        ChipKind::Head => 0,
        ChipKind::Branch => 1,
        ChipKind::Remote => 2,
        ChipKind::Tag => 3,
    }
}

/// Converts one probe_core row to the Slint struct (the copy Slint's model API requires).
pub fn graph_row(row: &Row, paths: &mut [String; 8], cull_x: f32) -> GraphRow {
    let g = GEOMETRY;
    lane_paths(row, paths, cull_x);
    let node_x =
        g.pad as f32 + row.node_lane as f32 * g.lane_width as f32 + g.lane_width as f32 / 2.0;
    let chip = |i: usize| row.refs.get(i);
    let shown = row.refs.len().min(2);
    GraphRow {
        index: row.index as i32,
        sha: row.short_sha.into(),
        subject: row.subject.into(),
        author: row.author_name.into(),
        date: row.date.into(),
        initials: row.author_initials.into(),
        avatar: rgb(AVATAR_PALETTE[row.avatar_color as usize % 8]),
        node_x,
        node_color: rgb(LANE_PALETTE[row.node_color as usize % 8]),
        merge: row.is_merge,
        graph_w: g.pad as f32 * 2.0 + row.width.max(row.node_lane + 1) as f32 * g.lane_width as f32,
        chip_count: shown as i32,
        chip1: chip(0).map(|c| c.name.into()).unwrap_or_default(),
        chip1_kind: chip(0).map(|c| chip_kind(c.kind)).unwrap_or(1),
        chip1_head: chip(0).map(|c| c.is_head).unwrap_or(false),
        chip2: chip(1).map(|c| c.name.into()).unwrap_or_default(),
        chip2_kind: chip(1).map(|c| chip_kind(c.kind)).unwrap_or(1),
        chip2_head: chip(1).map(|c| c.is_head).unwrap_or(false),
        more: (row.refs.len() - shown) as i32,
        p0: paths[0].as_str().into(),
        p1: paths[1].as_str().into(),
        p2: paths[2].as_str().into(),
        p3: paths[3].as_str().into(),
        p4: paths[4].as_str().into(),
        p5: paths[5].as_str().into(),
        p6: paths[6].as_str().into(),
        p7: paths[7].as_str().into(),
    }
}

/// The graph list's model: a virtual model over the snapshot. Slint asks for the rows it
/// instantiates; each request is served from a window of laid-out rows that is refilled when the
/// request falls outside it. Nothing is copied for rows that are never shown.
///
/// In streaming mode (`scroll-stream` bench) the rows come instead from `streamed`, filled from a
/// background thread in batches.
pub struct GraphModel {
    snap: &'static Snapshot,
    rows: RefCell<Rows<'static>>,
    paths: RefCell<[String; 8]>,
    count: Cell<usize>,
    streamed: RefCell<Option<Vec<GraphRow>>>,
    notify: ModelNotify,
    /// Lanes right of this x are culled (see `lane_paths`); infinite when culling is off.
    cull_x: Cell<f32>,
    /// Set the first time Slint asks for a row (used to detect the first frame with rows).
    pub first_row_requested: Cell<bool>,
    /// `--trivial-rows`: rows carry no data (the view draws one fixed text per row).
    trivial: Cell<bool>,
    /// Streaming of row counts only (the `scroll-stream` bench): rows are still read lazily
    /// from the snapshot, as in `probe-gpui`.
    count_stream: Cell<bool>,
}

impl GraphModel {
    pub fn new(snap: &'static Snapshot) -> Rc<Self> {
        Rc::new(GraphModel {
            snap,
            rows: RefCell::new(Rows::new(snap)),
            paths: RefCell::new(Default::default()),
            count: Cell::new(snap.row_count() as usize),
            streamed: RefCell::new(None),
            notify: ModelNotify::default(),
            cull_x: Cell::new(if cull_enabled() { 360.0 } else { f32::INFINITY }),
            first_row_requested: Cell::new(false),
            trivial: Cell::new(false),
            count_stream: Cell::new(false),
        })
    }

    /// `--trivial-rows`: no data is read from probe-core for any row.
    pub fn set_trivial(&self, on: bool) {
        self.trivial.set(on);
    }

    /// Streaming of row counts only: the model starts empty and grows with `set_streamed_count`.
    pub fn start_count_stream(&self) {
        self.count_stream.set(true);
        self.count.set(0);
        self.notify.reset();
    }

    /// The streamed count grew to `n` rows (rows are read lazily from the snapshot).
    pub fn set_streamed_count(&self, n: usize) {
        let old = self.count.get();
        if n > old {
            self.count.set(n);
            self.notify.row_added(old, n - old);
        }
    }

    /// The graph column was resized: rows are rebuilt with the new culling limit.
    pub fn set_column_width(&self, w: f32) {
        if cull_enabled() && w != self.cull_x.get() {
            self.cull_x.set(w);
            if self.streamed.borrow().is_none() {
                self.notify.reset();
            }
        }
    }

    pub fn cull_x(&self) -> f32 {
        self.cull_x.get()
    }

    /// Switches to streaming mode with no rows.
    pub fn start_stream(&self) {
        *self.streamed.borrow_mut() = Some(Vec::with_capacity(self.snap.row_count() as usize));
        self.count.set(0);
        self.notify.reset();
    }

    /// Appends a batch delivered by the background thread (streaming mode).
    pub fn append(&self, batch: Vec<GraphRow>) {
        let mut s = self.streamed.borrow_mut();
        let Some(v) = s.as_mut() else { return };
        let first = v.len();
        let n = batch.len();
        v.extend(batch);
        self.count.set(v.len());
        drop(s);
        self.notify.row_added(first, n);
    }
}

impl Model for GraphModel {
    type Data = GraphRow;

    fn row_count(&self) -> usize {
        self.count.get()
    }

    fn row_data(&self, i: usize) -> Option<GraphRow> {
        if i >= self.count.get() {
            return None;
        }
        self.first_row_requested.set(true);
        if self.trivial.get() {
            return Some(GraphRow {
                index: i as i32,
                ..Default::default()
            });
        }
        if let Some(v) = self.streamed.borrow().as_ref() {
            return v.get(i).cloned();
        }
        let i = i as u32;
        let mut rows = self.rows.borrow_mut();
        if !rows.range().contains(&i) {
            let start = i.saturating_sub(WINDOW_ROWS / 4);
            rows.fill(start..start + WINDOW_ROWS, &RowOptions::default());
        }
        let row = rows.get((i - rows.range().start) as usize);
        Some(graph_row(
            &row,
            &mut self.paths.borrow_mut(),
            self.cull_x.get(),
        ))
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

/// Characters of a diff line handed to Slint. The fixture's minified JSON lines reach 10,062
/// bytes; shaping such a line on every frame it is visible is wasteful, so the view shows (and
/// scrolls horizontally over) at most this many characters and clips the rest.
pub const DIFF_MAX_CHARS: usize = 400;

/// The diff view's model: a virtual model over a parsed `probe_core::diff::Diff`.
pub struct DiffModel {
    diff: &'static Diff,
    notify: ModelNotify,
}

impl DiffModel {
    pub fn new(diff: &'static Diff) -> Rc<Self> {
        Rc::new(DiffModel {
            diff,
            notify: ModelNotify::default(),
        })
    }
    /// Longest shown line in characters (capped), for the horizontal scroll extent.
    pub fn max_chars(&self) -> usize {
        (0..self.diff.len())
            .map(|i| self.diff.line_text(i).chars().count().min(DIFF_MAX_CHARS))
            .max()
            .unwrap_or(0)
    }
}

impl Model for DiffModel {
    type Data = DiffRow;

    fn row_count(&self) -> usize {
        self.diff.len()
    }

    fn row_data(&self, i: usize) -> Option<DiffRow> {
        let line = self.diff.lines().get(i)?;
        let text = self.diff.line_text(i);
        let text = match text.char_indices().nth(DIFF_MAX_CHARS) {
            Some((cut, _)) => &text[..cut],
            None => text,
        };
        let num = |n: Option<u32>| {
            n.map(|n| SharedString::from(n.to_string()))
                .unwrap_or_default()
        };
        Some(DiffRow {
            kind: match line.kind {
                DiffLineKind::FileHeader => 0,
                DiffLineKind::HunkHeader => 1,
                DiffLineKind::Context => 2,
                DiffLineKind::Added => 3,
                DiffLineKind::Removed => 4,
                DiffLineKind::NoNewline => 5,
            },
            old: num(line.old_line),
            new: num(line.new_line),
            text: text.into(),
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

/// Lane culling is on unless `PROBE_NO_CULL` is set (kept switchable for measurements).
pub fn cull_enabled() -> bool {
    std::env::var_os("PROBE_NO_CULL").is_none()
}

/// All local branch names in the snapshot (from the ref chips), in row order.
pub fn local_branches(snap: &Snapshot) -> Vec<SharedString> {
    let mut out = Vec::new();
    for row in 0..snap.row_count() {
        for chip in snap.chips(row) {
            if chip.kind == ChipKind::Branch {
                out.push(chip.name.into());
            }
        }
    }
    out
}

/// The probe: window plus controller state.
pub struct Probe {
    pub app: AppWindow,
    pub snap: &'static Snapshot,
    pub graph: Rc<GraphModel>,
}

impl Probe {
    /// Builds the window over `snap`. Works on any Slint backend, including the testing one.
    pub fn new(snap: &'static Snapshot) -> Result<Probe, slint::PlatformError> {
        let app = AppWindow::new()?;
        let state = app.global::<AppState>();
        let geo = app.global::<Geo>();
        geo.set_row_height(GEOMETRY.row_height as f32);
        geo.set_node_diameter(GEOMETRY.node_diameter as f32);
        geo.set_merge_dot(GEOMETRY.merge_dot_diameter as f32);
        geo.set_stroke(GEOMETRY.stroke as f32);
        let lanes: Vec<Color> = LANE_PALETTE.iter().map(|&c| rgb(c)).collect();
        app.global::<Theme>()
            .set_lanes(ModelRc::from(Rc::new(VecModel::from(lanes))));

        let graph = GraphModel::new(snap);
        state.set_rows(ModelRc::from(graph.clone()));
        state.set_row_count(snap.row_count() as i32);

        // Left panel: branch names, filtered live.
        let all_branches = Rc::new(local_branches(snap));
        let branch_model = Rc::new(VecModel::from((*all_branches).clone()));
        state.set_branches(ModelRc::from(branch_model.clone()));
        {
            let all = all_branches.clone();
            state.on_filter_edited(move |text| {
                let needle = text.to_lowercase();
                let filtered: Vec<SharedString> = all
                    .iter()
                    .filter(|b| needle.is_empty() || b.to_lowercase().contains(&needle))
                    .cloned()
                    .collect();
                branch_model.set_vec(filtered);
            });
        }

        // Graph column resized with the divider (on release).
        {
            let graph = graph.clone();
            state.on_graph_width_committed(move |w| graph.set_column_width(w));
        }

        // Selection and the details panel.
        {
            let weak = app.as_weak();
            state.on_select(move |i| {
                if let Some(app) = weak.upgrade() {
                    select_row(&app, snap, i);
                }
            });
        }

        // Row names for the drop menu.
        state.on_row_label(move |row| {
            if row < 0 || row as u32 >= snap.row_count() {
                return SharedString::default();
            }
            match snap.chips(row as u32).next() {
                Some(chip) => chip.name.into(),
                None => snap.sha_hex(row as u32)[..7].into(),
            }
        });

        // Context menu choices: recorded in the status line only.
        {
            let weak = app.as_weak();
            state.on_menu_action(move |row, action| {
                if let Some(app) = weak.upgrade() {
                    let sha = &snap.sha_hex(row as u32)[..7];
                    app.global::<AppState>()
                        .set_status(format!("{action} ({sha})").into());
                }
            });
        }

        Ok(Probe { app, snap, graph })
    }

    /// `--trivial-rows`: every graph row becomes one short fixed text, with no data behind it.
    pub fn set_trivial_rows(&self, on: bool) {
        self.graph.set_trivial(on);
        self.app.global::<AppState>().set_trivial_rows(on);
    }

    /// Attaches the diff shown by "Open diff" and the D key.
    pub fn set_diff(&self, diff: &'static Diff) {
        let model = DiffModel::new(diff);
        let state = self.app.global::<AppState>();
        state.set_diff_max_chars(model.max_chars() as i32);
        state.set_diff_line_count(diff.len() as i32);
        state.set_diff_rows(ModelRc::from(model));
    }
}

/// Selects row `i` and fills the details panel.
pub fn select_row(app: &AppWindow, snap: &Snapshot, i: i32) {
    let n = snap.row_count() as i32;
    if n == 0 {
        return;
    }
    let i = i.clamp(0, n - 1);
    let state = app.global::<AppState>();
    state.set_selected(i);
    let row = i as u32;
    let rows = snap.rows(
        row..row + 1,
        &RowOptions {
            date_style: DateStyle::Absolute,
            now: None,
        },
    );
    let r = rows.get(0);
    let parents: Vec<String> = snap
        .parents(row)
        .iter()
        .map(|&p| snap.sha_hex(p)[..10].to_string())
        .collect();
    let refs: Vec<&str> = r.refs.iter().map(|c| c.name).collect();
    state.set_details(Details {
        sha: snap.sha_hex(row).into(),
        author: r.author_name.into(),
        email: r.author_email.into(),
        date: r.date.into(),
        subject: r.subject.into(),
        parents: if parents.is_empty() {
            "none".into()
        } else {
            parents.join("  ").into()
        },
        refs: if refs.is_empty() {
            "none".into()
        } else {
            refs.join(", ").into()
        },
    });
}
