//! The widths of the columns and which branch and tag labels fit in the first one.

use super::geometry::natural_width;

/// The width of the branch and tag column.
pub const LABEL_W: f32 = 184.;
/// The narrowest the graph column may be dragged to.
pub const GRAPH_MIN: f32 = 72.;
/// The widest the graph column grows by itself, for the history's lanes and the uncommitted
/// row's snake lane alike: eleven lanes fully visible. A lane further right is drawn in its
/// real place and clipped; dragging the column's edge wider reveals it.
pub const GRAPH_AUTO_MAX: f32 = 360.;
/// The widest the graph column may be dragged to for a narrow history; see [`graph_max`].
pub const GRAPH_MAX: f32 = 720.;
/// The widest the graph column may be dragged to for a history `lanes` lanes wide: [`GRAPH_MAX`],
/// or the width that shows every lane when that is more.
pub fn graph_max(lanes: impl Into<Lanes>) -> f32 {
    let lanes = lanes.into();
    GRAPH_MAX.max(natural_width(lanes.history.max(lanes.marker)))
}
/// The width of the author column.
pub const AUTHOR_W: f32 = 132.;
/// The width of the date column.
pub const DATE_W: f32 = 104.;
/// The width of the SHA column.
pub const SHA_W: f32 = 68.;
/// The least the message column keeps, in both layouts.
pub const MESSAGE_MIN: f32 = 160.;
/// Space kept at the right of every row: the scrollbar lives in it (4 px inset and 10 px wide).
pub const RIGHT_PAD: f32 = 14.;
/// The width of the single author/date column of the compact layout (the mockup's 108 px).
pub const META_W: f32 = 108.;
/// The least the branch and tag column shrinks to, before the graph column gives anything up:
/// part of one chip stays visible.
pub const LABEL_MIN: f32 = 40.;
/// The least the graph column shrinks to when the centre is short of room: one lane.
pub const GRAPH_FLOOR: f32 = 36.;
/// The widest the branch and tag column may be dragged to.
pub const LABEL_MAX: f32 = 420.;
/// The narrowest the author column may be dragged to: the avatar and a little of the name.
pub const AUTHOR_MIN: f32 = 72.;
/// The widest the author column may be dragged to.
pub const AUTHOR_MAX: f32 = 400.;
/// The narrowest the date column may be dragged to.
pub const DATE_MIN: f32 = 56.;
/// The widest the date column may be dragged to.
pub const DATE_MAX: f32 = 240.;
/// The narrowest the SHA column may be dragged to. Seven characters of Menlo at 11.5 px take
/// 7 x 6.92 = 48.5 px, and the cell has 8 px of left padding, so they need 56.5 px. The old
/// minimum of 56 left 48 px after the padding, 0.5 px short, and the seventh character wrapped.
/// 58 keeps the whole hash in view.
pub const SHA_MIN: f32 = 58.;
/// The widest the SHA column may be dragged to.
pub const SHA_MAX: f32 = 160.;
/// The narrowest the date column of the compact layout may be dragged to.
pub const META_MIN: f32 = 56.;
/// The widest the date column of the compact layout may be dragged to.
pub const META_MAX: f32 = 240.;

/// The narrowest centre that gets the wide layout.
pub const WIDE_CENTRE_MIN: f32 =
    LABEL_W + GRAPH_MIN + MESSAGE_MIN + AUTHOR_W + DATE_W + SHA_W + RIGHT_PAD;

/// Whether a centre `layout` wide gets the wide layout (else the compact one).
pub fn is_wide(layout: f32) -> bool {
    layout >= WIDE_CENTRE_MIN
}

/// The two ways the centre is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A header row and six columns: branch/tag, graph, message, author, date and SHA.
    Wide,
    /// The mockup's default: no header, and author, date and SHA collapse into one
    /// [`META_W`] column that shows the relative date.
    Compact,
}

/// How the centre's width is shared out. The message column takes what the others leave, so
/// `labels + graph + message + meta + RIGHT_PAD` is the centre's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget {
    /// The layout.
    pub mode: Mode,
    /// The branch and tag column.
    pub labels: f32,
    /// The graph column.
    pub graph: f32,
    /// The message column.
    pub message: f32,
    /// The columns after the message: author, date and SHA together in wide, the one date column
    /// in compact.
    pub meta: f32,
    /// The author column; 0 in compact.
    pub author: f32,
    /// The date column; 0 in compact.
    pub date: f32,
    /// The SHA column; 0 in compact.
    pub sha: f32,
}

/// The column widths the user has chosen by dragging; `None` where the user has not. Kept for the
/// session; the window saves them in the settings file (see `crate::session`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chosen {
    /// The branch and tag column.
    pub labels: Option<f32>,
    /// The graph column.
    pub graph: Option<f32>,
    /// The author column (wide layout).
    pub author: Option<f32>,
    /// The date column (wide layout).
    pub date: Option<f32>,
    /// The SHA column (wide layout).
    pub sha: Option<f32>,
    /// The date column of the compact layout.
    pub meta: Option<f32>,
    /// The one-column graph beside an open diff: its whole width, the labels column and, at the
    /// right end against the diff, the strip.
    pub narrow: Option<f32>,
}

/// The dividers between two columns. The message column is the one that takes what the others
/// leave, so it has no width of its own to choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divider {
    /// Between the branch and tag column and the graph.
    LabelsGraph,
    /// Between the graph and the message.
    GraphMessage,
    /// Between the message and what follows it: the author column in wide, the date column in
    /// compact.
    MessageRight,
    /// Between the author and date columns (wide only).
    AuthorDate,
    /// Between the date and SHA columns (wide only).
    DateSha,
}

impl Chosen {
    /// The widths with every one that equals its column's default taken out, so that a default is
    /// saved as nothing. The graph column has no fixed default (it is chosen from the history
    /// until the user drags it), so it is never taken out here.
    pub fn without_defaults(&self) -> Chosen {
        let apart = |width: Option<f32>, default: f32| width.filter(|w| (w - default).abs() > 0.01);
        Chosen {
            labels: apart(self.labels, LABEL_W),
            graph: self.graph,
            author: apart(self.author, AUTHOR_W),
            date: apart(self.date, DATE_W),
            sha: apart(self.sha, SHA_W),
            meta: apart(self.meta, META_W),
            narrow: apart(self.narrow, NARROW_W),
        }
    }
}

/// The width of the one-column graph at rest: the strip, with no labels column.
pub const NARROW_W: f32 = 44.;
/// The widest the one-column graph can be dragged: the strip and a labels column 300 points wide.
pub const NARROW_MAX: f32 = 344.;

/// What the diff beside the one-column graph keeps, when the centre allows it: what the centre
/// keeps at least ([`crate::shell::panels::CENTRE_MIN`], the panels give way to it) less the
/// strip, so that at the least centre the graph is the strip and nothing is cut.
pub const DIFF_MIN: f32 = crate::shell::panels::CENTRE_MIN - NARROW_W;

/// The widest the one-column graph may be drawn in a centre `centre` points wide (the graph and
/// the diff together): the diff keeps [`DIFF_MIN`], and the strip is never cut. A centre that is
/// not known (zero, not a number) holds nothing back.
pub fn narrow_room(centre: f32) -> f32 {
    if centre.is_nan() || centre <= 0. {
        return NARROW_MAX;
    }
    (centre - DIFF_MIN).clamp(NARROW_W, NARROW_MAX)
}

/// The width of the one-column graph beside an open diff: the strip and, when the user has dragged
/// its edge, the labels column to its left.
pub fn narrow_width(chosen: &Chosen) -> f32 {
    chosen
        .narrow
        .map_or(NARROW_W, |w| w.clamp(NARROW_W, NARROW_MAX))
}

/// The width drawn in a centre `centre` wide: the chosen one, cut to [`narrow_room`]. The chosen
/// width is not changed by it.
pub fn narrow_shown(chosen: &Chosen, centre: f32) -> f32 {
    narrow_width(chosen).min(narrow_room(centre))
}

/// The widths after the edge of the one-column graph is dragged to `x` from its left edge, cut to
/// the limits of the strip and to the room the diff leaves in a centre `centre` wide.
pub fn drag_narrow(chosen: &Chosen, x: f32, centre: f32) -> Chosen {
    Chosen {
        narrow: Some(x.clamp(NARROW_W, narrow_room(centre))),
        ..*chosen
    }
}

/// The widths after a double-click on the edge of the one-column graph: it goes back to the strip.
pub fn reset_narrow(chosen: &Chosen) -> Chosen {
    Chosen {
        narrow: None,
        ..*chosen
    }
}

/// The widths after a double-click on `divider`, in the layout `mode`: the column to the left of
/// the divider goes back to its default (the graph column to being chosen from the history, not
/// to a width). Every other width stays as it was. The message column has no width of its own, so
/// its divider (`MessageRight`) puts nothing back, and the SHA column, which has no divider on
/// its right, cannot be put back from an edge.
pub fn reset(chosen: &Chosen, divider: Divider, mode: Mode) -> Chosen {
    let mut out = *chosen;
    match (divider, mode) {
        (Divider::LabelsGraph, _) => out.labels = None,
        (Divider::GraphMessage, _) => out.graph = None,
        (Divider::MessageRight, _) => {}
        (Divider::AuthorDate, Mode::Wide) => out.author = None,
        (Divider::DateSha, Mode::Wide) => out.date = None,
        // The layout has no such divider.
        (Divider::AuthorDate | Divider::DateSha, Mode::Compact) => {}
    }
    out
}

/// How many lanes the graph column has to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Lanes {
    /// The widest row of the history loaded so far, in lanes.
    pub history: u32,
    /// The lanes up to and including the snake's lane of the uncommitted row (its column plus
    /// one); `0` without that row.
    pub marker: u32,
}

impl From<u32> for Lanes {
    /// A history with no uncommitted row.
    fn from(history: u32) -> Self {
        Lanes { history, marker: 0 }
    }
}

/// Shares out a centre `centre` wide, for a history `lanes` lanes wide, with the widths the user
/// has chosen by dragging (`chosen`; a column the user has not dragged has its own width).
///
/// Which layout is used depends on `centre` alone, never on `chosen`, so that a drag cannot flip
/// the layout under the pointer. Chosen widths are cut to each column's limits, and what does not
/// fit is taken back from the columns in turn, never below their minimum, so that the message
/// column keeps [`MESSAGE_MIN`].
pub fn budget(centre: f32, lanes: impl Into<Lanes>, chosen: &Chosen) -> Budget {
    budget_in(centre, centre, lanes, chosen)
}

/// [`budget`], with the layout chosen from `layout` (or from `centre`, if it is less) instead of
/// from `centre` alone. The window passes the centre width the right panel leaves while it is
/// open, so that collapsing the panel to its strip never switches the layout: the rows do not
/// move under the pointer, and the width the panel gives up goes to the message column (the
/// columns on its left grow back only to their own widths).
pub fn budget_in(layout: f32, centre: f32, lanes: impl Into<Lanes>, chosen: &Chosen) -> Budget {
    let lanes = lanes.into();
    let auto_graph = auto_graph_width(lanes);
    let most = graph_max(lanes);
    let labels_wanted = chosen
        .labels
        .map_or(LABEL_W, |w| w.clamp(LABEL_MIN, LABEL_MAX));
    if is_wide(layout.min(centre)) {
        let graph_wanted = chosen
            .graph
            .map_or(auto_graph, |w| w.clamp(GRAPH_MIN, most));
        // Labels, graph, author, date, SHA: the widths wanted and the least each keeps.
        let mut width = [
            labels_wanted,
            graph_wanted,
            chosen
                .author
                .map_or(AUTHOR_W, |w| w.clamp(AUTHOR_MIN, AUTHOR_MAX)),
            chosen.date.map_or(DATE_W, |w| w.clamp(DATE_MIN, DATE_MAX)),
            chosen.sha.map_or(SHA_W, |w| w.clamp(SHA_MIN, SHA_MAX)),
        ];
        const LEAST: [f32; 5] = [LABEL_MIN, GRAPH_MIN, AUTHOR_MIN, DATE_MIN, SHA_MIN];
        // The graph gives way first, then the labels, then the columns on the right.
        const GIVE_WAY: [usize; 5] = [1, 0, 2, 3, 4];
        let mut excess = width.iter().sum::<f32>() - (centre - RIGHT_PAD - MESSAGE_MIN);
        for i in GIVE_WAY {
            if excess <= 0. {
                break;
            }
            let cut = (width[i] - LEAST[i]).min(excess);
            width[i] -= cut;
            excess -= cut;
        }
        let [labels, graph, author, date, sha] = width;
        return Budget {
            mode: Mode::Wide,
            labels,
            graph,
            message: centre - RIGHT_PAD - labels - graph - author - date - sha,
            meta: author + date + sha,
            author,
            date,
            sha,
        };
    }
    // Compact. What the message and the date column keep is taken first; the labels shrink to
    // their minimum before the graph gives anything up, and the graph never goes below one lane.
    let meta = chosen
        .meta
        .map_or(META_W, |w| w.clamp(META_MIN, META_MAX))
        .min(centre - RIGHT_PAD - MESSAGE_MIN - LABEL_MIN - GRAPH_FLOOR)
        .max(META_MIN);
    let room = centre - RIGHT_PAD - meta - MESSAGE_MIN;
    // A graph column the drag fixed while the centre was short of room may be below GRAPH_MIN.
    let graph_wanted = chosen
        .graph
        .map_or(auto_graph, |w| w.clamp(GRAPH_FLOOR, most));
    let (mut labels, mut graph) = (labels_wanted, graph_wanted);
    if labels + graph > room {
        labels = (room - graph).max(LABEL_MIN);
    }
    if labels + graph > room {
        graph = (room - labels).max(GRAPH_FLOOR);
    }
    Budget {
        mode: Mode::Compact,
        labels,
        graph,
        message: (centre - RIGHT_PAD - meta - labels - graph).max(0.),
        meta,
        author: 0.,
        date: 0.,
        sha: 0.,
    }
}

impl Budget {
    /// Where `divider` is, from the left edge of the centre; `None` when the layout has no such
    /// divider.
    pub fn divider_x(&self, divider: Divider) -> Option<f32> {
        let message_end = self.labels + self.graph + self.message;
        match (divider, self.mode) {
            (Divider::LabelsGraph, _) => Some(self.labels),
            (Divider::GraphMessage, _) => Some(self.labels + self.graph),
            (Divider::MessageRight, _) => Some(message_end),
            (Divider::AuthorDate, Mode::Wide) => Some(message_end + self.author),
            (Divider::DateSha, Mode::Wide) => Some(message_end + self.author + self.date),
            (Divider::AuthorDate | Divider::DateSha, Mode::Compact) => None,
        }
    }
}

/// How far a column of `a` and the one next to it may be dragged: the width `a` gets when the two
/// share `total` and the divider is at `pos` from the start of `a`. Each column keeps its least
/// and stays within its most; the least wins when the two cannot both be kept.
fn split(total: f32, pos: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let lo = a.0.max(total - b.1);
    let hi = a.1.min(total - b.0);
    pos.min(hi).max(lo)
}

const MESSAGE_LIMITS: (f32, f32) = (MESSAGE_MIN, f32::INFINITY);

/// The widths after the user drags `divider` to `x` (from the left edge of the centre), in a
/// centre laid out as `budget` for a history `lanes` lanes wide. The two columns next to the
/// divider trade width between them and no other column moves; each keeps its limits, and the
/// message column keeps [`MESSAGE_MIN`]. A divider the layout does not have changes nothing.
///
/// A column that is narrower than it wants to be, because the centre is short of room, is fixed
/// at the width it has: it would otherwise grow back as the drag frees room, and move a divider
/// that is not the one being dragged.
pub fn drag(
    chosen: &Chosen,
    budget: &Budget,
    lanes: impl Into<Lanes>,
    divider: Divider,
    x: f32,
) -> Chosen {
    let lanes = lanes.into();
    let graph_limits = (GRAPH_MIN, graph_max(lanes));
    let Some(at) = budget.divider_x(divider) else {
        return *chosen;
    };
    let mut out = *chosen;
    let (b, wide) = (budget, budget.mode == Mode::Wide);
    // What every column would be in a centre with room for all of them.
    let wanted = self::budget(1.0e6, lanes, chosen);
    let fix = |chosen: &mut Option<f32>, now: f32, wanted: f32| {
        if (now - wanted).abs() > 0.01 {
            *chosen = Some(now);
        }
    };
    fix(&mut out.labels, b.labels, wanted.labels);
    fix(&mut out.graph, b.graph, wanted.graph);
    if wide {
        fix(&mut out.author, b.author, wanted.author);
        fix(&mut out.date, b.date, wanted.date);
        fix(&mut out.sha, b.sha, wanted.sha);
    }
    // The start of the left column, the widths of the two, and their limits.
    let (start, left, right, left_limits, right_limits) = match divider {
        Divider::LabelsGraph => (0., b.labels, b.graph, (LABEL_MIN, LABEL_MAX), graph_limits),
        Divider::GraphMessage => (b.labels, b.graph, b.message, graph_limits, MESSAGE_LIMITS),
        Divider::MessageRight if wide => (
            b.labels + b.graph,
            b.message,
            b.author,
            MESSAGE_LIMITS,
            (AUTHOR_MIN, AUTHOR_MAX),
        ),
        Divider::MessageRight => (
            b.labels + b.graph,
            b.message,
            b.meta,
            MESSAGE_LIMITS,
            (META_MIN, META_MAX),
        ),
        Divider::AuthorDate => (
            at - b.author,
            b.author,
            b.date,
            (AUTHOR_MIN, AUTHOR_MAX),
            (DATE_MIN, DATE_MAX),
        ),
        Divider::DateSha => (
            at - b.date,
            b.date,
            b.sha,
            (DATE_MIN, DATE_MAX),
            (SHA_MIN, SHA_MAX),
        ),
    };
    let total = left + right;
    let new_left = split(total, x - start, left_limits, right_limits);
    let (new_left, new_right) = (Some(new_left), Some(total - new_left));
    match divider {
        Divider::LabelsGraph => (out.labels, out.graph) = (new_left, new_right),
        Divider::GraphMessage => out.graph = new_left,
        Divider::MessageRight if wide => out.author = new_right,
        Divider::MessageRight => out.meta = new_right,
        Divider::AuthorDate => (out.author, out.date) = (new_left, new_right),
        Divider::DateSha => (out.date, out.sha) = (new_left, new_right),
    }
    out
}

/// The width of the graph column before the user drags it: the width that shows the lanes loaded
/// so far and the snake's lane (whichever is wider), between [`GRAPH_MIN`] and
/// [`GRAPH_AUTO_MAX`].
pub fn auto_graph_width(lanes: impl Into<Lanes>) -> f32 {
    let lanes = lanes.into();
    natural_width(lanes.history.max(lanes.marker)).clamp(GRAPH_MIN, GRAPH_AUTO_MAX)
}

/// The widest a label chip is.
pub const CHIP_MAX: f32 = 168.;
/// The space between two chips.
pub const CHIP_GAP: f32 = 4.;
/// The width reserved for the "+N" chip.
pub const MORE_W: f32 = 30.;

/// The average width of a character of a chip's text (11.5 px type), estimated.
pub(super) const CHAR_W: f32 = 6.4;
/// The average width of a character of a bold chip's text (the checked-out branch's, and
/// `HEAD`'s), estimated. Measured on the Mac's system font at 11.5 points, bold text is up to 8 %
/// wider than the estimate [`CHAR_W`] makes for the medium weight, and a name cut for that
/// estimate then lost its end to the chip's own ellipsis in one case of four; with this width
/// none did.
pub(super) const CHAR_W_BOLD: f32 = 7.2;

/// A chip's padding and border.
pub(super) const CHIP_CHROME: f32 = 18.;
/// A drawn label is never narrower than this: something of it stays visible.
const CHIP_MIN: f32 = 20.;

/// The width a chip for `name` takes: a text width estimated from the number of characters (no
/// text is shaped for this) plus its padding, at most [`CHIP_MAX`].
pub fn label_width(name: &str) -> f32 {
    label_width_in(name, false)
}

/// [`label_width`] for a chip drawn in bold (`bold`), whose letters are wider.
pub fn label_width_in(name: &str, bold: bool) -> f32 {
    let char_w = if bold { CHAR_W_BOLD } else { CHAR_W };
    (name.chars().count() as f32 * char_w + CHIP_CHROME).min(CHIP_MAX)
}

/// Which of a row's labels are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelFit {
    /// How many labels are drawn, from the first.
    pub shown: usize,
    /// How many are left out and counted in a "+N" chip.
    pub hidden: usize,
    /// The widest the last drawn label may be: the room left in the column.
    pub last_max: f32,
}

/// Decides how many of the labels with these `widths` are drawn in `available` pixels. The first
/// label is always drawn (cut short if it must be). A later one is drawn only whole, and only if
/// the "+N" chip still fits after it when labels remain.
pub fn fit_labels(widths: &[f32], available: f32) -> LabelFit {
    let Some(&first) = widths.first() else {
        return LabelFit {
            shown: 0,
            hidden: 0,
            last_max: available,
        };
    };
    let more = CHIP_GAP + MORE_W;
    let mut used = first;
    let mut shown = 1;
    for (i, &width) in widths.iter().enumerate().skip(1) {
        let needed = used + CHIP_GAP + width;
        let reserve = if i + 1 < widths.len() { more } else { 0. };
        if needed + reserve > available {
            break;
        }
        used = needed;
        shown += 1;
    }
    let hidden = widths.len() - shown;
    let before: f32 = widths[..shown - 1].iter().sum::<f32>() + CHIP_GAP * (shown - 1) as f32;
    let reserve = if hidden > 0 { more } else { 0. };
    LabelFit {
        shown,
        hidden,
        last_max: (available - reserve - before).max(CHIP_MIN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graph_column_grows_with_the_lanes_up_to_its_cap() {
        assert_eq!(
            auto_graph_width(1),
            GRAPH_MIN,
            "one lane is narrower than the minimum"
        );
        assert_eq!(auto_graph_width(5), 2. * 6. + 5. * 30.);
        // The history's own lanes grow the column to 360 points, as the snake's lane does.
        assert_eq!(auto_graph_width(9), 2. * 6. + 9. * 30.);
        assert_eq!(auto_graph_width(11), 342.);
        assert_eq!(auto_graph_width(12), 360.);
        assert_eq!(auto_graph_width(85), 360.);
        assert_eq!(auto_graph_width(u32::MAX), 360.);
        assert_eq!(auto_graph_width(0), GRAPH_MIN);
    }

    #[test]
    fn a_chip_is_wider_for_a_longer_name_and_never_wider_than_the_cap() {
        assert!(label_width("main") < label_width("feature/offline-sync"));
        assert!(label_width("main") > 20.);
        assert_eq!(label_width(&"x".repeat(500)), CHIP_MAX);
        assert!(label_width("") > 0.);
    }

    #[test]
    fn a_chip_width_counts_characters_not_bytes() {
        assert_eq!(label_width("ééééé"), label_width("eeeee"));
    }

    #[test]
    fn no_labels_show_nothing() {
        assert_eq!(
            fit_labels(&[], 168.),
            LabelFit {
                shown: 0,
                hidden: 0,
                last_max: 168.
            }
        );
    }

    #[test]
    fn labels_that_all_fit_are_all_drawn() {
        let fit = fit_labels(&[50., 60.], 168.);
        assert_eq!((fit.shown, fit.hidden), (2, 0));
    }

    #[test]
    fn a_label_that_does_not_fit_is_counted_not_cut() {
        // Two chips of 60 and the "+N" chip fit in the column, so the third is what is left out.
        const { assert!(60. + CHIP_GAP + 60. + CHIP_GAP + MORE_W <= 168.) };
        // 60 + 4 + 60 = 124; a third of 60 would need 188 and the "+N" chip must fit too.
        let fit = fit_labels(&[60., 60., 60.], 168.);
        assert_eq!((fit.shown, fit.hidden), (2, 1));
    }

    #[test]
    fn the_more_chip_has_room_reserved_when_labels_are_left_out() {
        // Two chips fit exactly (80 + 4 + 80 = 164) but with a third label the "+1" must fit
        // as well: only the first is drawn.
        let fit = fit_labels(&[80., 80., 80.], 168.);
        assert_eq!((fit.shown, fit.hidden), (1, 2));
        // Without a third label the second chip needs no "+N".
        let fit = fit_labels(&[80., 80.], 168.);
        assert_eq!((fit.shown, fit.hidden), (2, 0));
    }

    #[test]
    fn the_first_label_is_always_drawn_and_cut_to_the_room() {
        let fit = fit_labels(&[168.], 100.);
        assert_eq!((fit.shown, fit.hidden), (1, 0));
        assert_eq!(fit.last_max, 100.);
        let fit = fit_labels(&[168., 40.], 100.);
        assert_eq!((fit.shown, fit.hidden), (1, 1));
        assert_eq!(fit.last_max, 100. - CHIP_GAP - MORE_W);
    }

    #[test]
    fn a_tiny_room_still_draws_the_first_label_with_some_width() {
        let fit = fit_labels(&[100., 40.], 10.);
        assert_eq!(fit.shown, 1);
        assert!(fit.last_max >= 0.);
    }

    #[test]
    fn an_unlimited_room_draws_everything() {
        let widths = [40.; 50];
        let fit = fit_labels(&widths, 100_000.);
        assert_eq!((fit.shown, fit.hidden), (50, 0));
    }

    fn sum(b: &Budget) -> f32 {
        b.labels + b.graph + b.message + b.meta + RIGHT_PAD
    }

    fn none() -> Chosen {
        Chosen::default()
    }

    fn graph(width: f32) -> Chosen {
        Chosen {
            graph: Some(width),
            ..Chosen::default()
        }
    }

    #[test]
    fn six_columns_when_they_all_fit_with_the_message_at_its_minimum() {
        // 184 + 72 + 160 + 132 + 104 + 68 + 14 = 734.
        let b = budget(734., 1, &none());
        assert_eq!(b.mode, Mode::Wide);
        assert_eq!(
            (b.labels, b.graph, b.message, b.meta),
            (184., 72., 160., 304.)
        );
        assert_eq!(budget(733.5, 1, &none()).mode, Mode::Compact);
    }

    #[test]
    fn the_wide_test_is_the_one_the_budget_uses() {
        assert_eq!(WIDE_CENTRE_MIN, 734.);
        for centre in [0., 360., 660., 733.5, 733.99, 734., 734.5, 1180., 3000.] {
            assert_eq!(
                is_wide(centre),
                budget(centre, 1, &none()).mode == Mode::Wide,
                "centre {centre}"
            );
        }
    }

    #[test]
    fn a_wide_centre_gives_the_rest_to_the_message() {
        let b = budget(1180., 1, &none());
        assert_eq!(b.mode, Mode::Wide);
        assert_eq!(b.graph, 72.);
        assert_eq!(b.message, 1180. - 14. - 304. - 184. - 72.);
        assert_eq!(sum(&b), 1180.);
    }

    #[test]
    fn the_default_window_is_compact_with_the_full_label_column() {
        let b = budget(660., 1, &none());
        assert_eq!(b.mode, Mode::Compact);
        assert_eq!(b.meta, META_W);
        assert_eq!((b.labels, b.graph), (184., 72.));
        assert_eq!(b.message, 660. - 14. - 108. - 184. - 72.);
    }

    #[test]
    fn the_default_window_opens_wide_and_cuts_a_wide_historys_graph_to_fit() {
        // 1,280 with panels of 210 and 330 leaves a centre of 740, over the threshold of 734.
        let b = budget(740., 85, &none());
        assert_eq!(b.mode, Mode::Wide);
        // The graph gives way first (360 wanted): the labels keep their 184, the message its 160.
        assert_eq!((b.labels, b.message), (LABEL_W, MESSAGE_MIN));
        assert_eq!(b.graph, 740. - 14. - 184. - 160. - 132. - 104. - 68.);
        assert!(b.graph < GRAPH_AUTO_MAX);
    }

    #[test]
    fn a_wide_history_takes_room_from_the_labels_before_the_graph() {
        // 85 lanes want 360; labels 184 + 360 do not fit next to 160 + 108 + 14 in 660: the
        // labels shrink to their minimum, then the graph gives up what is still missing.
        let b = budget(660., 85, &none());
        assert_eq!(b.mode, Mode::Compact);
        assert_eq!((b.labels, b.graph, b.message), (40., 338., 160.));
        // In 700 the graph keeps its 360 and the labels keep what is left after it.
        let b = budget(700., 85, &none());
        assert_eq!(b.mode, Mode::Compact);
        assert_eq!((b.labels, b.graph, b.message), (58., 360., 160.));
    }

    #[test]
    fn when_the_labels_are_at_their_minimum_the_graph_gives_way() {
        let b = budget(380., 85, &none());
        assert_eq!(b.labels, LABEL_MIN);
        assert_eq!(b.graph, 380. - 14. - 108. - 160. - LABEL_MIN);
        assert_eq!(b.message, 160.);
        let b = budget(360., 85, &none());
        assert_eq!((b.labels, b.graph, b.message), (40., 38., 160.));
    }

    #[test]
    fn nothing_is_ever_laid_out_past_the_centre_and_the_message_keeps_its_minimum() {
        for centre in (358..2400).step_by(7) {
            for lanes in [0, 1, 2, 7, 40, 85, 5000] {
                for chosen in [None, Some(10.), Some(300.), Some(9000.)] {
                    let chosen = Chosen {
                        graph: chosen,
                        ..Chosen::default()
                    };
                    let b = budget(centre as f32, lanes, &chosen);
                    let why = format!("{centre} {lanes} {chosen:?} {b:?}");
                    assert!((sum(&b) - centre as f32).abs() < 0.01, "{why}");
                    assert!(b.message >= MESSAGE_MIN, "{why}");
                    assert!(b.labels >= LABEL_MIN && b.labels <= LABEL_W, "{why}");
                    assert!(
                        b.graph >= GRAPH_FLOOR && b.graph <= graph_max(lanes),
                        "{why}"
                    );
                    if b.mode == Mode::Wide {
                        assert!(b.graph >= GRAPH_MIN && b.labels == LABEL_W, "{why}");
                    }
                }
            }
        }
    }

    #[test]
    fn collapsing_the_right_panel_never_switches_the_layout_and_the_message_gets_the_room() {
        // The centre the open panel leaves, and the one the strip leaves, for a window `total`
        // wide with the default panels.
        for total in (1000..2600).step_by(10) {
            let open_centre = total as f32 - 240. - 380.;
            let collapsed_centre = total as f32 - 240. - 28.;
            for lanes in [0, 1, 7, 40, 85] {
                for chosen in [none(), all_chosen()] {
                    let open = budget_in(open_centre, open_centre, lanes, &chosen);
                    let shut = budget_in(open_centre, collapsed_centre, lanes, &chosen);
                    let why = format!("{total} {lanes} {chosen:?} {open:?} {shut:?}");
                    assert_eq!(open, budget(open_centre, lanes, &chosen), "{why}");
                    assert_eq!(open.mode, shut.mode, "{why}");
                    assert!((sum(&shut) - collapsed_centre).abs() < 0.01, "{why}");
                    assert!(shut.message >= MESSAGE_MIN, "{why}");
                    assert!(shut.message >= open.message, "{why}");
                    assert_eq!(
                        (open.meta, open.author, open.date, open.sha),
                        (shut.meta, shut.author, shut.date, shut.sha),
                        "{why}"
                    );
                    assert!(
                        shut.labels >= open.labels && shut.graph >= open.graph,
                        "{why}"
                    );
                    if shut.mode == Mode::Compact {
                        assert!(shut.labels <= LABEL_MAX && shut.graph <= GRAPH_MAX, "{why}");
                    }
                }
            }
        }
        // At the default window, 1280: compact both ways (centres 660 and 1012). A narrow history:
        // the message takes all 352 points.
        let open = budget_in(660., 660., 1, &none());
        let shut = budget_in(660., 1012., 1, &none());
        assert_eq!((open.mode, shut.mode), (Mode::Compact, Mode::Compact));
        assert_eq!((open.labels, shut.labels), (LABEL_W, LABEL_W));
        assert_eq!(shut.message - open.message, 352.);
        // A wide history (the graph at its automatic 360, cut to 338 in 660): open, the labels
        // were cut to 40; collapsed they grow back to their 184, and the message takes the rest.
        let open = budget_in(660., 660., 40, &none());
        let shut = budget_in(660., 1012., 40, &none());
        assert_eq!((open.graph, shut.graph), (338., GRAPH_AUTO_MAX));
        assert_eq!((open.labels, shut.labels), (40., LABEL_W));
        assert_eq!(
            shut.message - open.message,
            1012. - 660. - (184. - 40.) - (360. - 338.)
        );
    }

    #[test]
    fn a_chosen_graph_width_is_kept_when_there_is_room_and_cut_when_there_is_not() {
        assert_eq!(budget(1800., 1, &graph(300.)).graph, 300.);
        assert_eq!(budget(1800., 1, &graph(9000.)).graph, GRAPH_MAX);
        // 1000 wide: 1000 - 14 - 304 - 160 - 184 = 338 is all the graph may take.
        assert_eq!(budget(1000., 1, &graph(600.)).graph, 338.);
        assert_eq!(budget(1800., 1, &graph(10.)).graph, GRAPH_MIN);
    }

    // ---- the columns the user has dragged ------------------------------------------------------

    fn all_chosen() -> Chosen {
        Chosen {
            labels: Some(250.),
            graph: Some(100.),
            author: Some(150.),
            date: Some(90.),
            sha: Some(80.),
            meta: Some(130.),
            narrow: None,
        }
    }

    #[test]
    fn every_chosen_wide_width_is_kept_when_there_is_room() {
        let b = budget(1400., 1, &all_chosen());
        assert_eq!(b.mode, Mode::Wide);
        assert_eq!(
            (b.labels, b.graph, b.author, b.date, b.sha),
            (250., 100., 150., 90., 80.)
        );
        assert_eq!(b.meta, 150. + 90. + 80.);
        assert_eq!(sum(&b), 1400.);
    }

    #[test]
    fn chosen_widths_are_cut_to_their_limits() {
        let low = Chosen {
            labels: Some(1.),
            graph: Some(1.),
            author: Some(1.),
            date: Some(1.),
            sha: Some(1.),
            meta: Some(1.),
            narrow: None,
        };
        let b = budget(1800., 1, &low);
        assert_eq!(
            (b.labels, b.graph, b.author, b.date, b.sha),
            (LABEL_MIN, GRAPH_MIN, AUTHOR_MIN, DATE_MIN, SHA_MIN)
        );
        let high = Chosen {
            labels: Some(1e6),
            graph: Some(1e6),
            author: Some(1e6),
            date: Some(1e6),
            sha: Some(1e6),
            meta: Some(1e6),
            narrow: None,
        };
        let b = budget(6000., 1, &high);
        assert_eq!(
            (b.labels, b.graph, b.author, b.date, b.sha),
            (LABEL_MAX, GRAPH_MAX, AUTHOR_MAX, DATE_MAX, SHA_MAX)
        );
        assert_eq!(budget(500., 1, &low).meta, META_MIN);
        assert!(budget(500., 1, &high).meta <= META_MAX);
    }

    #[test]
    fn the_layout_depends_on_the_centre_alone_never_on_the_chosen_widths() {
        for chosen in [
            none(),
            all_chosen(),
            Chosen {
                labels: Some(LABEL_MAX),
                ..none()
            },
        ] {
            assert_eq!(budget(733.5, 1, &chosen).mode, Mode::Compact);
            assert_eq!(budget(734., 1, &chosen).mode, Mode::Wide);
        }
    }

    #[test]
    fn too_much_chosen_is_given_back_graph_first_then_labels_then_the_right_columns() {
        let wanted = Chosen {
            labels: Some(300.),
            graph: Some(300.),
            ..none()
        };
        // 734 leaves 734 - 14 - 160 = 560 for the five columns; 300 + 300 + 304 = 904 wanted.
        let b = budget(734., 1, &wanted);
        assert_eq!(b.mode, Mode::Wide);
        assert_eq!(b.graph, GRAPH_MIN);
        // The graph gave up 228, the labels the other 116.
        assert_eq!(b.labels, 300. - 116.);
        assert_eq!(b.message, MESSAGE_MIN);
        assert_eq!(sum(&b), 734.);
        let b = budget(
            734.,
            1,
            &Chosen {
                author: Some(400.),
                ..wanted
            },
        );
        assert_eq!((b.graph, b.labels), (GRAPH_MIN, LABEL_MIN));
        assert_eq!(b.message, MESSAGE_MIN);
        assert_eq!(sum(&b), 734.);
    }

    #[test]
    fn the_compact_date_column_can_be_chosen_and_never_squeezes_the_message() {
        let b = budget(
            660.,
            1,
            &Chosen {
                meta: Some(150.),
                ..none()
            },
        );
        assert_eq!((b.mode, b.meta), (Mode::Compact, 150.));
        assert_eq!(b.message, 660. - 14. - 150. - 184. - 72.);
        let b = budget(
            380.,
            1,
            &Chosen {
                meta: Some(META_MAX),
                ..none()
            },
        );
        assert!(b.message >= MESSAGE_MIN, "{b:?}");
        assert_eq!(sum(&b), 380.);
    }

    #[test]
    fn nothing_chosen_is_laid_out_past_the_centre_or_below_a_minimum() {
        let extremes = [None, Some(1.), Some(180.), Some(1e6)];
        for centre in (358..2600).step_by(23) {
            for lanes in [0, 7, 85] {
                for (i, a) in extremes.iter().enumerate() {
                    for b in &extremes[i..] {
                        let chosen = Chosen {
                            labels: *a,
                            graph: *b,
                            author: *b,
                            date: *a,
                            sha: *b,
                            meta: *a,
                            narrow: None,
                        };
                        let budget = budget(centre as f32, lanes, &chosen);
                        let why = format!("{centre} {lanes} {chosen:?} {budget:?}");
                        assert!((sum(&budget) - centre as f32).abs() < 0.01, "{why}");
                        assert!(budget.message >= MESSAGE_MIN, "{why}");
                        assert!(
                            budget.labels >= LABEL_MIN && budget.labels <= LABEL_MAX,
                            "{why}"
                        );
                        assert!(
                            budget.graph >= GRAPH_FLOOR && budget.graph <= graph_max(lanes),
                            "{why}"
                        );
                        if budget.mode == Mode::Wide {
                            assert!(budget.graph >= GRAPH_MIN, "{why}");
                            assert!(budget.author >= AUTHOR_MIN, "{why}");
                            assert!(budget.date >= DATE_MIN, "{why}");
                            assert!(budget.sha >= SHA_MIN, "{why}");
                            assert_eq!(budget.meta, budget.author + budget.date + budget.sha);
                        } else {
                            assert!(budget.meta >= META_MIN && budget.meta <= META_MAX, "{why}");
                            assert_eq!((budget.author, budget.date, budget.sha), (0., 0., 0.));
                        }
                    }
                }
            }
        }
    }

    // ---- dragging a divider --------------------------------------------------------------------

    const DIVIDERS: [Divider; 5] = [
        Divider::LabelsGraph,
        Divider::GraphMessage,
        Divider::MessageRight,
        Divider::AuthorDate,
        Divider::DateSha,
    ];

    /// The widths of the columns in layout order, the message included.
    fn columns(b: &Budget) -> Vec<f32> {
        match b.mode {
            Mode::Wide => vec![b.labels, b.graph, b.message, b.author, b.date, b.sha],
            Mode::Compact => vec![b.labels, b.graph, b.message, b.meta],
        }
    }

    #[test]
    fn a_divider_is_where_the_columns_on_its_left_end() {
        let b = budget(1400., 1, &none());
        assert_eq!(b.divider_x(Divider::LabelsGraph), Some(b.labels));
        assert_eq!(b.divider_x(Divider::GraphMessage), Some(b.labels + b.graph));
        let end = b.labels + b.graph + b.message;
        assert_eq!(b.divider_x(Divider::MessageRight), Some(end));
        assert_eq!(b.divider_x(Divider::AuthorDate), Some(end + b.author));
        assert_eq!(b.divider_x(Divider::DateSha), Some(end + b.author + b.date));
        let c = budget(660., 1, &none());
        assert_eq!(c.divider_x(Divider::MessageRight), Some(660. - 14. - 108.));
        assert_eq!(c.divider_x(Divider::AuthorDate), None);
        assert_eq!(c.divider_x(Divider::DateSha), None);
    }

    #[test]
    fn dragging_a_divider_to_where_it_is_changes_nothing() {
        for centre in [660., 1400.] {
            let b = budget(centre, 1, &none());
            for d in DIVIDERS {
                let Some(x) = b.divider_x(d) else { continue };
                let after = budget(centre, 1, &drag(&none(), &b, 1, d, x));
                assert_eq!(columns(&after), columns(&b), "{d:?} at {centre}");
            }
        }
    }

    #[test]
    fn a_divider_trades_width_between_its_two_neighbours_and_moves_no_other() {
        for centre in [660., 1400.] {
            let b = budget(centre, 1, &none());
            let before = columns(&b);
            for d in DIVIDERS {
                let Some(x) = b.divider_x(d) else { continue };
                // The index of the column on the left of the divider.
                let left = match d {
                    Divider::LabelsGraph => 0,
                    Divider::GraphMessage => 1,
                    Divider::MessageRight => 2,
                    Divider::AuthorDate => 3,
                    Divider::DateSha => 4,
                };
                // Not the direction in which a column is already at its minimum.
                let deltas: &[f32] = match d {
                    Divider::LabelsGraph => &[-30.],
                    Divider::GraphMessage => &[25.],
                    Divider::DateSha => &[-30.],
                    _ => &[-30., 25.],
                };
                for &delta in deltas {
                    let after = columns(&budget(centre, 1, &drag(&none(), &b, 1, d, x + delta)));
                    for (i, (was, now)) in before.iter().zip(&after).enumerate() {
                        let want = if i == left {
                            was + delta
                        } else if i == left + 1 {
                            was - delta
                        } else {
                            *was
                        };
                        assert!(
                            (now - want).abs() < 0.01,
                            "{d:?} {delta} at {centre}: {before:?} -> {after:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_drag_of_one_divider_keeps_every_column_between_its_limits_wherever_it_ends() {
        for centre in [380., 660., 734., 1180., 2000.] {
            let b = budget(centre, 1, &none());
            for d in DIVIDERS {
                let mut x = -80.;
                while x < centre + 80. {
                    let chosen = drag(&none(), &b, 1, d, x);
                    let after = budget(centre, 1, &chosen);
                    let why = format!("{d:?} to {x} at {centre}: {after:?}");
                    assert_eq!(after.mode, b.mode, "{why}");
                    assert!(after.message >= MESSAGE_MIN, "{why}");
                    assert!((sum(&after) - centre).abs() < 0.01, "{why}");
                    if after.mode == Mode::Wide {
                        assert!(after.labels >= LABEL_MIN, "{why}");
                        assert!(after.graph >= GRAPH_MIN, "{why}");
                        assert!(after.author >= AUTHOR_MIN, "{why}");
                        assert!(after.date >= DATE_MIN, "{why}");
                        assert!(after.sha >= SHA_MIN, "{why}");
                    } else {
                        assert!(after.labels >= LABEL_MIN, "{why}");
                        assert!(after.meta >= META_MIN, "{why}");
                    }
                    // Only the two neighbours of the divider changed.
                    let changed = columns(&after)
                        .iter()
                        .zip(columns(&b))
                        .filter(|(a, b)| (*a - b).abs() > 0.01)
                        .count();
                    assert!(changed <= 2, "{why}: {changed} columns changed");
                    x += 11.;
                }
            }
        }
    }

    #[test]
    fn a_drag_with_the_right_panel_collapsed_keeps_every_column_between_its_limits() {
        // The centre the open panel leaves chooses the layout; the strip's centre is shared out.
        for (open, shut) in [(380., 732.), (660., 1012.), (733., 1085.), (1180., 1532.)] {
            for lanes in [1, 85] {
                let b = budget_in(open, shut, lanes, &none());
                for d in DIVIDERS {
                    let mut x = -80.;
                    while x < shut + 80. {
                        let chosen = drag(&none(), &b, lanes, d, x);
                        let after = budget_in(open, shut, lanes, &chosen);
                        let why = format!("{d:?} to {x} at {open}/{shut}: {after:?}");
                        assert_eq!(after.mode, b.mode, "{why}");
                        assert!(after.message >= MESSAGE_MIN, "{why}");
                        assert!((sum(&after) - shut).abs() < 0.01, "{why}");
                        assert!(
                            after.labels >= LABEL_MIN && after.graph >= GRAPH_FLOOR,
                            "{why}"
                        );
                        if after.mode == Mode::Compact {
                            assert!(after.meta >= META_MIN && after.meta <= META_MAX, "{why}");
                        }
                        let changed = columns(&after)
                            .iter()
                            .zip(columns(&b))
                            .filter(|(a, b)| (*a - b).abs() > 0.01)
                            .count();
                        assert!(changed <= 2, "{why}: {changed} columns changed");
                        x += 11.;
                    }
                }
            }
        }
    }

    #[test]
    fn dragging_keeps_what_was_chosen_before() {
        let b = budget(1400., 1, &none());
        let first = drag(
            &none(),
            &b,
            1,
            Divider::AuthorDate,
            b.divider_x(Divider::AuthorDate).unwrap() + 20.,
        );
        let b2 = budget(1400., 1, &first);
        let second = drag(&first, &b2, 1, Divider::LabelsGraph, 120.);
        let b3 = budget(1400., 1, &second);
        assert_eq!(
            b3.author, b2.author,
            "the author column is as it was dragged"
        );
        assert_eq!(b3.labels, 120.);
    }

    #[test]
    fn a_column_squeezed_by_a_short_centre_is_fixed_where_it_is_when_another_divider_drags() {
        // 85 lanes want a graph of 360; in 660 the labels give way to their 40, and the graph to 338.
        let b = budget(660., 85, &none());
        assert_eq!((b.labels, b.graph, b.message), (40., 338., 160.));
        let x = b.divider_x(Divider::MessageRight).unwrap();
        let chosen = drag(&none(), &b, 85, Divider::MessageRight, x + 20.);
        let after = budget(660., 85, &chosen);
        assert_eq!(
            (after.labels, after.graph, after.message, after.meta),
            (40., 338., 180., 88.),
            "only the message and the date column changed"
        );
        // The squeezed labels keep their width in a wider centre, where they would have grown.
        let wider = budget(900., 85, &chosen);
        assert_eq!(wider.labels, 40.);
        assert_eq!(budget(900., 85, &none()).labels, LABEL_W);
    }

    fn lanes(history: u32, marker: u32) -> Lanes {
        Lanes { history, marker }
    }

    #[test]
    fn the_graph_column_grows_to_show_the_snakes_lane_up_to_360_points() {
        // The snake's lane 7 (8 lanes) needs 6 + 8 * 30 + 6; a narrow history grows to it.
        assert_eq!(auto_graph_width(lanes(3, 8)), 252.);
        assert_eq!(auto_graph_width(lanes(3, 11)), 342.);
        // Past twelve lanes the cap of 360 stands, for the snake and the history alike.
        assert_eq!(auto_graph_width(lanes(3, 30)), 360.);
        assert_eq!(auto_graph_width(lanes(85, 30)), 360.);
        assert_eq!(auto_graph_width(lanes(85, u32::MAX)), 360.);
        // Without a marker, or with one that already fits, the history's own width stands.
        assert_eq!(auto_graph_width(lanes(85, 0)), 360.);
        assert_eq!(auto_graph_width(lanes(85, 5)), 360.);
        assert_eq!(auto_graph_width(lanes(9, 5)), 6. * 2. + 9. * 30.);
        assert_eq!(auto_graph_width(lanes(1, 0)), GRAPH_MIN);
        assert_eq!(auto_graph_width(lanes(2, 3)), 2. * 6. + 3. * 30.);
        // A history wider than the marker's lane keeps its own width.
        assert_eq!(auto_graph_width(lanes(6, 2)), 2. * 6. + 6. * 30.);
        assert_eq!(auto_graph_width(7), auto_graph_width(lanes(7, 0)));
    }

    #[test]
    fn the_budget_gives_the_graph_the_snakes_lane_and_a_dragged_width_still_wins() {
        let b = budget(1400., lanes(3, 8), &none());
        assert_eq!(
            (b.graph, b.message),
            (252., 1400. - 14. - 184. - 252. - 304.)
        );
        assert_eq!(budget(1400., lanes(85, 30), &none()).graph, 360.);
        assert_eq!(budget(1400., lanes(85, 0), &none()).graph, 360.);
        assert_eq!(budget(1400., lanes(85, 30), &graph(300.)).graph, 300.);
        assert_eq!(budget(1400., lanes(85, 30), &graph(100.)).graph, 100.);
        // A dragged width goes as far as every lane needs (85 lanes: 2562), when the centre
        // has the room: 1400 - 14 - 184 - 304 - 160 = 738 here.
        assert_eq!(budget(1400., lanes(85, 30), &graph(9000.)).graph, 738.);
    }

    #[test]
    fn what_the_wider_graph_takes_comes_from_the_columns_that_give_way_first() {
        // Wide, 1000: 184 + 360 + 304 would leave the message 138; the graph itself gives up the
        // 22 points that are missing, the labels and the columns on the right keep theirs.
        let b = budget(1000., lanes(85, 30), &none());
        assert_eq!(b.mode, Mode::Wide);
        assert_eq!((b.labels, b.graph, b.message), (184., 338., 160.));
        assert_eq!(b.meta, 304.);
        // Compact, 660: the labels shrink to their minimum first, then the graph gives way.
        let b = budget(660., lanes(85, 30), &none());
        assert_eq!(b.mode, Mode::Compact);
        assert_eq!((b.labels, b.graph, b.message), (40., 338., 160.));
        // In 700 the graph keeps its 360 and the labels keep what is left after it.
        let b = budget(700., lanes(85, 30), &none());
        assert_eq!((b.labels, b.graph, b.message), (58., 360., 160.));
    }

    #[test]
    fn with_the_snakes_lane_nothing_is_laid_out_past_the_centre_and_the_message_keeps_its_minimum()
    {
        for centre in (358..2400).step_by(11) {
            for history in [0, 1, 7, 85, 5000] {
                for marker in [0, 1, 8, 12, 30, u32::MAX] {
                    for chosen in [None, Some(10.), Some(300.), Some(9000.)] {
                        let chosen = Chosen {
                            graph: chosen,
                            ..Chosen::default()
                        };
                        let b = budget(centre as f32, lanes(history, marker), &chosen);
                        let why = format!("{centre} {history} {marker} {chosen:?} {b:?}");
                        assert!((sum(&b) - centre as f32).abs() < 0.01, "{why}");
                        assert!(b.message >= MESSAGE_MIN, "{why}");
                        assert!(b.labels >= LABEL_MIN && b.labels <= LABEL_W, "{why}");
                        let most = graph_max(lanes(history, marker));
                        assert!(b.graph >= GRAPH_FLOOR && b.graph <= most, "{why}");
                        if b.mode == Mode::Wide {
                            assert!(b.graph >= GRAPH_MIN && b.labels == LABEL_W, "{why}");
                        }
                        if chosen.graph.is_none() {
                            assert!(b.graph <= GRAPH_AUTO_MAX, "{why}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_drag_of_another_divider_does_not_fix_a_graph_that_grew_for_the_snake() {
        let l = lanes(85, 30);
        let b = budget(1800., l, &none());
        assert_eq!(b.graph, 360.);
        let x = b.divider_x(Divider::MessageRight).unwrap();
        let chosen = drag(&none(), &b, l, Divider::MessageRight, x + 20.);
        assert_eq!(chosen.graph, None, "the graph column is still automatic");
    }

    #[test]
    fn the_cap_of_360_points_shows_eleven_lanes_fully_and_not_twelve() {
        use super::super::geometry::natural_width;
        for lanes in 1..=11 {
            let width = auto_graph_width(lanes);
            assert!(
                width >= natural_width(lanes) || width == GRAPH_MIN,
                "{lanes}"
            );
        }
        assert!(natural_width(11) <= GRAPH_AUTO_MAX);
        assert!(
            natural_width(12) > GRAPH_AUTO_MAX,
            "twelve lanes need 372 points"
        );
    }

    // ---- the graph column may be dragged as wide as the lanes need -----------------------------

    #[test]
    fn the_graph_column_may_be_dragged_wide_enough_for_every_lane_of_the_history() {
        use super::super::geometry::natural_width;
        // A history that fits the old limit keeps it.
        assert_eq!(graph_max(1), GRAPH_MAX);
        assert_eq!(graph_max(23), GRAPH_MAX);
        // A wider one shows every lane: 6 + 85 * 30 + 6 points for 85 lanes.
        assert_eq!(graph_max(85), natural_width(85));
        assert_eq!(graph_max(lanes(3, 100)), natural_width(100));
        assert_eq!(graph_max(lanes(100, 3)), natural_width(100));
    }

    #[test]
    fn a_dragged_graph_edge_reveals_the_lanes_beyond_720_points_as_far_as_the_centre_allows() {
        // 85 lanes, a wide centre of 3000: 3000 - 14 - 184 - 304 - 160 = 2338 is what the graph
        // may take, more than the 720 of a narrow history.
        let b = budget(3000., 85, &none());
        assert_eq!(b.graph, 360.);
        let x = b.divider_x(Divider::GraphMessage).unwrap();
        let chosen = drag(&none(), &b, 85, Divider::GraphMessage, x + 2000.);
        let after = budget(3000., 85, &chosen);
        assert_eq!((after.graph, after.message), (2338., 160.));
        // A history of three lanes stays limited to 720 wherever the edge goes.
        let b = budget(3000., 3, &none());
        let x = b.divider_x(Divider::GraphMessage).unwrap();
        let chosen = drag(&none(), &b, 3, Divider::GraphMessage, x + 2000.);
        assert_eq!(budget(3000., 3, &chosen).graph, GRAPH_MAX);
        // The minimum does not change.
        assert_eq!(budget(3000., 85, &graph(10.)).graph, GRAPH_MIN);
    }

    // ---- the double-click on a divider and the defaults ----------------------------------------

    const ALL: [Divider; 5] = [
        Divider::LabelsGraph,
        Divider::GraphMessage,
        Divider::MessageRight,
        Divider::AuthorDate,
        Divider::DateSha,
    ];

    fn all_dragged() -> Chosen {
        Chosen {
            labels: Some(150.),
            graph: Some(300.),
            author: Some(100.),
            date: Some(90.),
            sha: Some(80.),
            meta: Some(120.),
            narrow: None,
        }
    }

    #[test]
    fn a_double_click_puts_back_the_column_left_of_the_divider_and_no_other() {
        let all = all_dragged();
        let cases = [
            (
                Divider::LabelsGraph,
                Mode::Wide,
                Chosen {
                    labels: None,
                    ..all
                },
            ),
            (
                Divider::GraphMessage,
                Mode::Wide,
                Chosen { graph: None, ..all },
            ),
            // The message column has no width of its own to put back.
            (Divider::MessageRight, Mode::Wide, all),
            (
                Divider::AuthorDate,
                Mode::Wide,
                Chosen {
                    author: None,
                    ..all
                },
            ),
            (Divider::DateSha, Mode::Wide, Chosen { date: None, ..all }),
            (
                Divider::LabelsGraph,
                Mode::Compact,
                Chosen {
                    labels: None,
                    ..all
                },
            ),
            (
                Divider::GraphMessage,
                Mode::Compact,
                Chosen { graph: None, ..all },
            ),
            (Divider::MessageRight, Mode::Compact, all),
        ];
        for (divider, mode, want) in cases {
            assert_eq!(reset(&all, divider, mode), want, "{divider:?} in {mode:?}");
        }
    }

    #[test]
    fn the_sha_column_cannot_be_put_back_from_an_edge() {
        let all = all_dragged();
        for divider in ALL {
            for mode in [Mode::Wide, Mode::Compact] {
                assert_eq!(reset(&all, divider, mode).sha, all.sha, "{divider:?}");
            }
        }
    }

    #[test]
    fn the_graph_column_goes_back_to_the_history_not_to_a_width() {
        let out = reset(&all_dragged(), Divider::GraphMessage, Mode::Wide);
        assert_eq!(out.graph, None);
        // With nothing chosen the column is the one the lanes need.
        let b = budget(1800., 5, &out);
        assert_eq!(b.graph, auto_graph_width(5));
        let b = budget(1800., 40, &out);
        assert_eq!(b.graph, auto_graph_width(40));
        assert_ne!(auto_graph_width(5), auto_graph_width(40));
    }

    #[test]
    fn a_double_click_on_a_divider_the_layout_lacks_changes_nothing() {
        let all = all_dragged();
        assert_eq!(reset(&all, Divider::AuthorDate, Mode::Compact), all);
        assert_eq!(reset(&all, Divider::DateSha, Mode::Compact), all);
    }

    #[test]
    fn a_reset_of_nothing_changes_nothing() {
        for divider in [
            Divider::LabelsGraph,
            Divider::GraphMessage,
            Divider::MessageRight,
            Divider::AuthorDate,
            Divider::DateSha,
        ] {
            assert_eq!(reset(&none(), divider, Mode::Wide), none());
        }
    }

    #[test]
    fn a_width_that_is_the_default_is_saved_as_nothing() {
        let at_default = Chosen {
            labels: Some(LABEL_W),
            graph: Some(300.),
            author: Some(AUTHOR_W + 0.004),
            date: Some(DATE_W),
            sha: Some(SHA_W),
            meta: Some(META_W),
            narrow: None,
        };
        assert_eq!(
            at_default.without_defaults(),
            Chosen {
                graph: Some(300.),
                ..none()
            }
        );
    }

    #[test]
    fn a_width_that_is_not_the_default_is_kept() {
        let all = all_dragged();
        assert_eq!(all.without_defaults(), all);
        let close = Chosen {
            labels: Some(LABEL_W + 0.5),
            ..none()
        };
        assert_eq!(close.without_defaults(), close);
    }

    #[test]
    fn the_graph_width_is_kept_even_when_it_equals_the_one_the_history_gives() {
        // It was dragged: only a reset makes it follow the history again.
        let drawn = Chosen {
            graph: Some(auto_graph_width(3)),
            ..none()
        };
        assert_eq!(drawn.without_defaults(), drawn);
    }

    #[test]
    fn the_one_column_graph_is_the_strip_unless_its_edge_was_dragged() {
        assert_eq!(narrow_width(&Chosen::default()), NARROW_W);
        let wide = |w| Chosen {
            narrow: Some(w),
            ..Chosen::default()
        };
        assert_eq!(narrow_width(&wide(190.)), 190.);
        assert_eq!(narrow_width(&wide(10.)), NARROW_W);
        assert_eq!(narrow_width(&wide(1e6)), NARROW_MAX);
    }

    #[test]
    fn dragging_the_narrow_edge_sets_its_width_within_the_limits_and_touches_nothing_else() {
        let before = Chosen {
            labels: Some(210.),
            ..Chosen::default()
        };
        let after = drag_narrow(&before, 200., 2000.);
        assert_eq!(after.narrow, Some(200.));
        assert_eq!(after.labels, Some(210.));
        assert_eq!(drag_narrow(&before, -50., 0.).narrow, Some(NARROW_W));
        assert_eq!(drag_narrow(&before, 1e6, 0.).narrow, Some(NARROW_MAX));
    }

    #[test]
    fn a_narrow_width_that_is_the_strip_is_saved_as_nothing_and_a_reset_puts_it_back() {
        let at_rest = Chosen {
            narrow: Some(NARROW_W + 0.004),
            ..Chosen::default()
        };
        assert_eq!(at_rest.without_defaults().narrow, None);
        let dragged = Chosen {
            narrow: Some(150.),
            labels: Some(210.),
            ..Chosen::default()
        };
        assert_eq!(dragged.without_defaults().narrow, Some(150.));
        let reset = reset_narrow(&dragged);
        assert_eq!(reset.narrow, None);
        assert_eq!(reset.labels, Some(210.));
    }

    #[test]
    fn the_diff_keeps_its_minimum_when_the_centre_is_short() {
        assert_eq!(narrow_room(1000.), NARROW_MAX);
        assert_eq!(narrow_room(DIFF_MIN + NARROW_MAX), NARROW_MAX);
        assert_eq!(narrow_room(DIFF_MIN + 200.), 200.);
        // The strip is never cut, however small the centre.
        assert_eq!(narrow_room(crate::shell::panels::CENTRE_MIN), NARROW_W);
        assert_eq!(narrow_room(100.), NARROW_W);
        // A centre that is not known holds nothing back.
        assert_eq!(narrow_room(0.), NARROW_MAX);
        assert_eq!(narrow_room(-5.), NARROW_MAX);
        assert_eq!(narrow_room(f32::NAN), NARROW_MAX);
    }

    #[test]
    fn a_short_centre_shows_less_and_a_drag_in_it_is_held_but_the_choice_is_not_cut() {
        let chosen = Chosen {
            narrow: Some(300.),
            ..Chosen::default()
        };
        assert_eq!(narrow_shown(&chosen, 2000.), 300.);
        assert_eq!(narrow_shown(&chosen, DIFF_MIN + 150.), 150.);
        assert_eq!(narrow_shown(&chosen, 360.), NARROW_W);
        assert_eq!(narrow_width(&chosen), 300., "what is saved stays");
        let dragged = drag_narrow(&chosen, 340., DIFF_MIN + 150.);
        assert_eq!(dragged.narrow, Some(150.));
    }
}
