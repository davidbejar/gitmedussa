//! The small icons of the left panel, drawn as stroked paths: the mockup's SVGs on a 24 by 24
//! grid, scaled to the size asked for. There is no asset source in the product, so they are
//! painted like the glyphs of the commit details panel.
//!
//! The pixels they paint are not observable on the test platform (the standing exception for
//! painting); where they sit in the rows is.

use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Path, PathBuilder, Pixels, Point, Rgba, Style, Window, point, px,
};

/// One step of an icon path, in the 24 by 24 grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Op {
    /// Starts a new line at a point.
    M(f32, f32),
    /// A straight line to a point.
    L(f32, f32),
    /// A curve to the last two numbers, bent towards the first two.
    Q(f32, f32, f32, f32),
    /// A cubic curve to the last two numbers, with the two control points before.
    C(f32, f32, f32, f32, f32, f32),
    /// Closes the line back to where it started.
    Z,
    /// A whole circle: centre and radius.
    Circle(f32, f32, f32),
}

pub(crate) use Op::{C, Circle, L, M, Q, Z};

const CHEVRON_DOWN: &[Op] = &[M(6., 9.), L(12., 15.), L(18., 9.)];
const CHEVRON_RIGHT: &[Op] = &[M(9., 6.), L(15., 12.), L(9., 18.)];
const CHEVRON_LEFT: &[Op] = &[M(15., 6.), L(9., 12.), L(15., 18.)];
const LOCAL: &[Op] = &[
    M(5., 15.),
    L(5., 6.5),
    Q(5., 5., 6.5, 5.),
    L(17.5, 5.),
    Q(19., 5., 19., 6.5),
    L(19., 15.),
    Z,
    M(2.5, 18.5),
    L(21.5, 18.5),
];
const CLOUD: &[Op] = &[
    M(7.5, 18.5),
    L(17., 18.5),
    C(19.5, 18.5, 21.5, 16.8, 21.5, 14.5),
    C(21.5, 12.4, 19.8, 10.7, 17.6, 10.55),
    C(17.2, 7.9, 14.8, 6., 12., 6.),
    C(9., 6., 6.6, 8.3, 6.1, 11.4),
    C(4., 11.6, 2.4, 13.2, 2.4, 15.),
    C(2.4, 17., 4.5, 18.5, 7.5, 18.5),
    Z,
];
const STASH: &[Op] = &[
    M(3.5, 4.5),
    L(20.5, 4.5),
    L(20.5, 8.5),
    L(3.5, 8.5),
    Z,
    M(5., 8.5),
    L(5., 19.),
    Q(5., 20., 6., 20.),
    L(18., 20.),
    Q(19., 20., 19., 19.),
    L(19., 8.5),
    M(10., 12.5),
    L(14., 12.5),
];
const TAG: &[Op] = &[
    M(3.5, 12.),
    L(3.5, 4.5),
    Q(3.5, 3.5, 4.5, 3.5),
    L(12., 3.5),
    L(20.5, 12.),
    L(12., 20.5),
    Z,
    Circle(8., 8., 1.3),
];
const FOLDER: &[Op] = &[
    M(3.5, 7.),
    Q(3.5, 5.5, 5., 5.5),
    L(9.2, 5.5),
    L(11.2, 7.5),
    L(19., 7.5),
    Q(20.5, 7.5, 20.5, 9.),
    L(20.5, 17.5),
    Q(20.5, 19., 19., 19.),
    L(5., 19.),
    Q(3.5, 19., 3.5, 17.5),
    Z,
];
const BRANCH: &[Op] = &[
    Circle(6., 5., 2.2),
    Circle(6., 19., 2.2),
    Circle(18., 7., 2.2),
    M(6., 7.2),
    L(6., 16.8),
    M(18., 9.2),
    C(18., 14.2, 12., 13.6, 6.8, 17.4),
];
const TICK: &[Op] = &[M(5., 12.5), L(9.5, 17.), L(19., 7.)];
const ARROW_UP: &[Op] = &[
    M(12., 19.),
    L(12., 5.),
    M(6.5, 10.5),
    L(12., 5.),
    L(17.5, 10.5),
];
const ARROW_DOWN: &[Op] = &[
    M(12., 5.),
    L(12., 19.),
    M(6.5, 13.5),
    L(12., 19.),
    L(17.5, 13.5),
];
const FILTER: &[Op] = &[
    M(4., 6.),
    L(20., 6.),
    M(7., 12.),
    L(17., 12.),
    M(10., 18.),
    L(14., 18.),
];

// The finder's icons, from the paths of docs/design/mockup/Finder.dc.html (arcs are drawn with
// the same cubic curves the circles use).
const SEARCH: &[Op] = &[Circle(11., 11., 6.5), M(20., 20.), L(15.8, 15.8)];
const UNDO: &[Op] = &[
    M(9., 14.),
    L(4., 9.),
    L(9., 4.),
    M(4., 9.),
    L(14.5, 9.),
    C(17.54, 9., 20., 11.46, 20., 14.5),
    C(20., 17.54, 17.54, 20., 14.5, 20.),
    L(11., 20.),
];
const REDO: &[Op] = &[
    M(15., 14.),
    L(20., 9.),
    L(15., 4.),
    M(20., 9.),
    L(9.5, 9.),
    C(6.46, 9., 4., 11.46, 4., 14.5),
    C(4., 17.54, 6.46, 20., 9.5, 20.),
    L(13., 20.),
];
const STAGE_ALL: &[Op] = &[
    M(4., 6.5),
    Q(4., 4., 6.5, 4.),
    L(17.5, 4.),
    Q(20., 4., 20., 6.5),
    L(20., 17.5),
    Q(20., 20., 17.5, 20.),
    L(6.5, 20.),
    Q(4., 20., 4., 17.5),
    Z,
    M(12., 8.5),
    L(12., 15.5),
    M(8.5, 12.),
    L(15.5, 12.),
];
const UNSTAGE_ALL: &[Op] = &[
    M(4., 6.5),
    Q(4., 4., 6.5, 4.),
    L(17.5, 4.),
    Q(20., 4., 20., 6.5),
    L(20., 17.5),
    Q(20., 20., 17.5, 20.),
    L(6.5, 20.),
    Q(4., 20., 4., 17.5),
    Z,
    M(8.5, 12.),
    L(15.5, 12.),
];
const DISCARD: &[Op] = &[
    M(4., 7.),
    L(20., 7.),
    M(10., 11.),
    L(10., 17.),
    M(14., 11.),
    L(14., 17.),
    M(6., 7.),
    L(7., 20.),
    L(17., 20.),
    L(18., 7.),
    M(9., 7.),
    L(9., 4.),
    L(15., 4.),
    L(15., 7.),
];
const STASH_PUT: &[Op] = &[
    M(4., 13.),
    L(8.2, 13.),
    L(9.8, 15.6),
    L(14.2, 15.6),
    L(15.8, 13.),
    L(20., 13.),
    L(20., 19.),
    Q(20., 20.5, 18.5, 20.5),
    L(5.5, 20.5),
    Q(4., 20.5, 4., 19.),
    Z,
    M(12., 3.),
    L(12., 10.5),
    M(8.8, 7.5),
    L(12., 10.7),
    L(15.2, 7.5),
];
const STASH_POP: &[Op] = &[
    M(4., 13.),
    L(8.2, 13.),
    L(9.8, 15.6),
    L(14.2, 15.6),
    L(15.8, 13.),
    L(20., 13.),
    L(20., 19.),
    Q(20., 20.5, 18.5, 20.5),
    L(5.5, 20.5),
    Q(4., 20.5, 4., 19.),
    Z,
    M(12., 10.5),
    L(12., 3.),
    M(8.8, 6.2),
    L(12., 3.),
    L(15.2, 6.2),
];
const NEW_BRANCH: &[Op] = &[
    Circle(6., 5., 2.2),
    Circle(6., 19., 2.2),
    M(6., 7.2),
    L(6., 16.8),
    M(17., 4.),
    L(17., 11.),
    M(13.5, 7.5),
    L(20.5, 7.5),
    M(17., 14.),
    C(17., 17., 12., 17., 7.5, 17.6),
];
const FETCH: &[Op] = &[
    M(7.5, 18.5),
    L(17., 18.5),
    C(19.5, 18.5, 21.5, 16.8, 21.5, 14.5),
    C(21.5, 12.4, 19.8, 10.7, 17.6, 10.55),
    C(17.2, 7.9, 14.8, 6., 12., 6.),
    C(9., 6., 6.6, 8.3, 6.1, 11.4),
    C(4., 11.6, 2.4, 13.2, 2.4, 15.),
    C(2.4, 17., 4.5, 18.5, 7.5, 18.5),
    Z,
    M(12., 10.),
    L(12., 16.),
    M(9.5, 13.5),
    L(12., 16.),
    L(14.5, 13.5),
];
const DIFF: &[Op] = &[
    M(7., 4.),
    L(7., 14.),
    M(2., 9.),
    L(12., 9.),
    M(14., 19.),
    L(22., 19.),
    M(15., 3.),
    L(9., 21.),
];
/// The mockup's clock of the file history header: an open circle that ends in an arrow head, and
/// the hands.
const CLOCK: &[Op] = &[
    M(3.5, 12.),
    C(3.5, 16.69, 7.31, 20.5, 12., 20.5),
    C(16.69, 20.5, 20.5, 16.69, 20.5, 12.),
    C(20.5, 7.31, 16.69, 3.5, 12., 3.5),
    Q(8.59, 3.54, 6.1, 5.9),
    M(3.5, 4.5),
    L(3.5, 8.5),
    L(7.5, 8.5),
    M(12., 7.5),
    L(12., 12.),
    L(15., 14.),
];

/// The mockup's rename mark (a 14 unit drawing, here on the 24 grid): a rounded square with an
/// arrow in it.
const RENAME: &[Op] = &[
    M(6.8, 1.7),
    L(17.2, 1.7),
    Q(22.3, 1.7, 22.3, 6.8),
    L(22.3, 17.2),
    Q(22.3, 22.3, 17.2, 22.3),
    L(6.8, 22.3),
    Q(1.7, 22.3, 1.7, 17.2),
    L(1.7, 6.8),
    Q(1.7, 1.7, 6.8, 1.7),
    M(7.7, 12.),
    L(16.3, 12.),
    M(12.9, 8.6),
    L(16.3, 12.),
    L(12.9, 15.4),
];

/// Our own "window with a side bar": a rounded rectangle and a vertical bar near the left edge.
const SIDEBAR_LEFT: &[Op] = &[
    M(5.5, 4.5),
    L(18.5, 4.5),
    Q(21., 4.5, 21., 7.),
    L(21., 17.),
    Q(21., 19.5, 18.5, 19.5),
    L(5.5, 19.5),
    Q(3., 19.5, 3., 17.),
    L(3., 7.),
    Q(3., 4.5, 5.5, 4.5),
    Z,
    M(8.5, 4.5),
    L(8.5, 19.5),
];
/// The same window with the bar near the right edge: the mirror image.
const SIDEBAR_RIGHT: &[Op] = &[
    M(18.5, 4.5),
    L(5.5, 4.5),
    Q(3., 4.5, 3., 7.),
    L(3., 17.),
    Q(3., 19.5, 5.5, 19.5),
    L(18.5, 19.5),
    Q(21., 19.5, 21., 17.),
    L(21., 7.),
    Q(21., 4.5, 18.5, 4.5),
    Z,
    M(15.5, 4.5),
    L(15.5, 19.5),
];

const HISTORY: &[Op] = &[
    M(14., 3.),
    L(6.5, 3.),
    Q(5., 3., 5., 4.5),
    L(5., 19.5),
    Q(5., 21., 6.5, 21.),
    L(10.5, 21.),
    M(14., 3.),
    L(14., 8.),
    L(19., 8.),
    M(19., 8.),
    L(19., 10.),
    Circle(17., 17., 4.5),
    M(17., 15.),
    L(17., 17.),
    L(18.4, 18.4),
];
const REPO: &[Op] = &[
    M(5., 4.5),
    Q(5., 3., 6.5, 3.),
    L(18., 3.),
    L(18., 18.),
    L(6.5, 18.),
    Q(5., 18., 5., 19.5),
    Z,
    M(5., 19.5),
    Q(5., 21., 6.5, 21.),
    L(18., 21.),
];

/// An open eye: the branch is shown ("Show all", and the hover of a row that can be hidden).
const EYE: &[Op] = &[
    M(2., 12.),
    C(5., 7., 8.5, 5.5, 12., 5.5),
    C(15.5, 5.5, 19., 7., 22., 12.),
    C(19., 17., 15.5, 18.5, 12., 18.5),
    C(8.5, 18.5, 5., 17., 2., 12.),
    Z,
    Circle(12., 12., 3.),
];
/// A closed eye: a lid with three lashes. The branch is hidden.
const EYE_CLOSED: &[Op] = &[
    M(2.5, 10.),
    C(5.5, 15., 8.5, 16.5, 12., 16.5),
    C(15.5, 16.5, 18.5, 15., 21.5, 10.),
    M(6.2, 14.6),
    L(4.4, 17.4),
    M(12., 16.5),
    L(12., 19.8),
    M(17.8, 14.6),
    L(19.6, 17.4),
];
/// A viewfinder: four corners round a dot. Show this branch alone.
const SOLO: &[Op] = &[
    M(3., 8.),
    L(3., 4.5),
    Q(3., 3., 4.5, 3.),
    L(8., 3.),
    M(16., 3.),
    L(19.5, 3.),
    Q(21., 3., 21., 4.5),
    L(21., 8.),
    M(21., 16.),
    L(21., 19.5),
    Q(21., 21., 19.5, 21.),
    L(16., 21.),
    M(8., 21.),
    L(4.5, 21.),
    Q(3., 21., 3., 19.5),
    L(3., 16.),
    Circle(12., 12., 3.),
];

/// Which icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    /// A fold arrow pointing down: the thing is open.
    ChevronDown,
    /// A fold arrow pointing right: the thing is folded.
    ChevronRight,
    /// An arrow pointing left: the strip of the collapsed right panel.
    ChevronLeft,
    /// The Local section.
    Local,
    /// The Remote section and a remote group.
    Cloud,
    /// The Stashes section and a stash.
    Stash,
    /// The Tags section and a tag.
    Tag,
    /// A branch folder.
    Folder,
    /// A branch.
    Branch,
    /// The mark of the checked-out branch.
    Tick,
    /// Commits ahead.
    ArrowUp,
    /// Commits behind.
    ArrowDown,
    /// The filter box's icon.
    Filter,
    /// The finder's magnifying glass.
    Search,
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Stage all changes.
    StageAll,
    /// Unstage all changes.
    UnstageAll,
    /// Discard changes (a bin).
    Discard,
    /// Put changes on the stash.
    StashPut,
    /// Pop the stash.
    StashPop,
    /// Create a branch.
    NewBranch,
    /// Fetch from the remotes.
    Fetch,
    /// A diff.
    Diff,
    /// A file's history.
    History,
    /// A repository (a book).
    Repo,
    /// A clock with an arrow going back: the file history screen's header.
    Clock,
    /// A rounded square with an arrow: "this commit renamed the file".
    Rename,
    /// A window with a side bar near its left edge: the left panel's collapse control.
    SidebarLeft,
    /// A window with a side bar near its right edge: the right panel's collapse control.
    SidebarRight,
    /// An open eye: a branch that is shown, and "Show all".
    Eye,
    /// A closed eye: a branch that is hidden.
    EyeClosed,
    /// A viewfinder: solo, show this branch alone.
    Solo,
}

impl Icon {
    /// Every icon, for the tests.
    #[cfg(test)]
    pub(crate) const ALL: [Icon; 33] = [
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::ChevronLeft,
        Icon::Local,
        Icon::Cloud,
        Icon::Stash,
        Icon::Tag,
        Icon::Folder,
        Icon::Branch,
        Icon::Tick,
        Icon::ArrowUp,
        Icon::ArrowDown,
        Icon::Filter,
        Icon::Search,
        Icon::Undo,
        Icon::Redo,
        Icon::StageAll,
        Icon::UnstageAll,
        Icon::Discard,
        Icon::StashPut,
        Icon::StashPop,
        Icon::NewBranch,
        Icon::Fetch,
        Icon::Diff,
        Icon::History,
        Icon::Repo,
        Icon::Clock,
        Icon::Rename,
        Icon::SidebarLeft,
        Icon::SidebarRight,
        Icon::Eye,
        Icon::EyeClosed,
        Icon::Solo,
    ];
}

impl Icon {
    fn ops(self) -> &'static [Op] {
        match self {
            Icon::ChevronDown => CHEVRON_DOWN,
            Icon::ChevronRight => CHEVRON_RIGHT,
            Icon::ChevronLeft => CHEVRON_LEFT,
            Icon::Local => LOCAL,
            Icon::Cloud => CLOUD,
            Icon::Stash => STASH,
            Icon::Tag => TAG,
            Icon::Folder => FOLDER,
            Icon::Branch => BRANCH,
            Icon::Tick => TICK,
            Icon::ArrowUp => ARROW_UP,
            Icon::ArrowDown => ARROW_DOWN,
            Icon::Filter => FILTER,
            Icon::Search => SEARCH,
            Icon::Undo => UNDO,
            Icon::Redo => REDO,
            Icon::StageAll => STAGE_ALL,
            Icon::UnstageAll => UNSTAGE_ALL,
            Icon::Discard => DISCARD,
            Icon::StashPut => STASH_PUT,
            Icon::StashPop => STASH_POP,
            Icon::NewBranch => NEW_BRANCH,
            Icon::Fetch => FETCH,
            Icon::Diff => DIFF,
            Icon::History => HISTORY,
            Icon::Repo => REPO,
            Icon::Clock => CLOCK,
            Icon::Rename => RENAME,
            Icon::SidebarLeft => SIDEBAR_LEFT,
            Icon::SidebarRight => SIDEBAR_RIGHT,
            Icon::Eye => EYE,
            Icon::EyeClosed => EYE_CLOSED,
            Icon::Solo => SOLO,
        }
    }
}

/// An icon `size` pixels square, drawn with a line `stroke` wide on the 24 unit grid, in `color`.
pub fn icon(which: Icon, size: f32, stroke: f32, color: Rgba) -> impl IntoElement {
    IconElement {
        which,
        size,
        stroke,
        color,
    }
}

/// The element of an icon: a square that does not grow or shrink and paints one path. A canvas
/// did the same with two boxed closures per icon per frame.
struct IconElement {
    which: Icon,
    size: f32,
    stroke: f32,
    color: Rgba,
}

impl Element for IconElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = px(self.size).into();
        style.size.height = px(self.size).into();
        style.flex_shrink = 0.;
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        _cx: &mut App,
    ) {
        paint(self.which, bounds, self.stroke, self.color, window);
    }
}

fn paint(which: Icon, bounds: Bounds<Pixels>, stroke: f32, color: Rgba, window: &mut Window) {
    if let Some(path) = icon_path(which, bounds, stroke) {
        window.paint_path(path, color);
    }
}

/// The paths the icons painted in the last frames, so that a path is built once, not once per
/// frame.
///
/// A path is built in window coordinates, and GPUI cannot move a built path, so the key is the
/// icon, its size, its stroke and where it sits, each as the exact bits of the number: the path
/// is a pure function of these, so an entry can never be stale. The scale factor is not part of
/// the key: the path is in logical pixels, GPUI bins it for the display's scale when it is painted
/// (unlike the stash head's shape, which has to be built per scale). A size or a stroke that
/// changes, or an icon that moves (the branch list scrolls), is simply another key.
///
/// Two generations of at most [`GENERATION`] paths each, so at most `2 * GENERATION` are held.
/// When the young one is full it becomes the old one and the old one is dropped. A path that is
/// used again while it is in the old generation moves back to the young one, so what a window
/// draws every frame stays; what scrolled away goes within two generations. Both maps are made
/// with their full room, so a lookup or an insert allocates nothing.
///
/// The memory: a path is 40 bytes a curve and an icon has 8 to 60 curves, so under 2.5 KB. A full
/// cache of the largest icons is about 600 KB; a frame of ordinary icons holds a fraction of that.
const GENERATION: usize = 128;

type Key = (Icon, u32, u32, u32, u32);

struct Cache {
    young: HashMap<Key, Path>,
    old: HashMap<Key, Path>,
}

impl Cache {
    fn new() -> Self {
        Self {
            young: HashMap::with_capacity(GENERATION),
            old: HashMap::with_capacity(GENERATION),
        }
    }

    fn keep(&mut self, key: Key, path: &Path) {
        if self.young.len() >= GENERATION {
            std::mem::swap(&mut self.young, &mut self.old);
            self.young.clear();
        }
        self.young.insert(key, path.clone());
    }
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::new());
}

/// The path of `which` in `bounds` with a line `stroke` wide on the 24 unit grid.
pub(crate) fn icon_path(which: Icon, bounds: Bounds<Pixels>, stroke: f32) -> Option<Path> {
    let key = (
        which,
        f32::from(bounds.origin.x).to_bits(),
        f32::from(bounds.origin.y).to_bits(),
        f32::from(bounds.size.width).to_bits(),
        stroke.to_bits(),
    );
    CACHE.with_borrow_mut(|cache| {
        if let Some(path) = cache.young.get(&key) {
            return Some(path.clone());
        }
        if let Some(path) = cache.old.remove(&key) {
            cache.keep(key, &path);
            return Some(path);
        }
        #[cfg(test)]
        stats::BUILDS.with(|n| n.set(n.get() + 1));
        let path = build_path(which.ops(), bounds, stroke)?;
        cache.keep(key, &path);
        Some(path)
    })
}

/// What the tests read of the cache.
#[cfg(test)]
pub(crate) mod stats {
    use std::cell::Cell;
    thread_local! {
        pub(crate) static BUILDS: Cell<usize> = const { Cell::new(0) };
    }
    /// Empties the cache and the count, so that a test starts from nothing on its thread.
    pub(crate) fn reset() {
        BUILDS.with(|n| n.set(0));
        super::CACHE.with_borrow_mut(|cache| *cache = super::Cache::new());
    }
    pub(crate) fn builds() -> usize {
        BUILDS.with(Cell::get)
    }
    pub(crate) fn held() -> usize {
        super::CACHE.with_borrow(|cache| cache.young.len() + cache.old.len())
    }
    /// The most paths the cache may hold, written out (not computed from `GENERATION`, so that a
    /// change of `GENERATION` or of the rule that rotates the generations is caught by a test).
    pub(crate) const BOUND: usize = 256;
}

fn build_path(ops: &[Op], bounds: Bounds<Pixels>, stroke: f32) -> Option<Path> {
    let scale = f32::from(bounds.size.width) / 24.;
    let at = |x: f32, y: f32| point(bounds.left() + px(x * scale), bounds.top() + px(y * scale));
    let mut path = PathBuilder::stroke(px((stroke * scale).max(1.)));
    trace(&mut path, ops, at);
    path.build().ok()
}

/// Adds `ops` to `path`, each point of the grid placed by `at`.
pub(crate) fn trace(path: &mut PathBuilder, ops: &[Op], at: impl Fn(f32, f32) -> Point<Pixels>) {
    for op in ops {
        match *op {
            M(x, y) => path.move_to(at(x, y)),
            L(x, y) => path.line_to(at(x, y)),
            Q(cx, cy, x, y) => path.curve_to(at(x, y), at(cx, cy)),
            C(c1x, c1y, c2x, c2y, x, y) => {
                path.cubic_bezier_to(at(x, y), at(c1x, c1y), at(c2x, c2y))
            }
            Z => path.close(),
            Circle(cx, cy, r) => {
                // Four cubic curves, the usual 0.5523 of the radius for the control points.
                let k = 0.5523 * r;
                path.move_to(at(cx + r, cy));
                path.cubic_bezier_to(at(cx, cy + r), at(cx + r, cy + k), at(cx + k, cy + r));
                path.cubic_bezier_to(at(cx - r, cy), at(cx - k, cy + r), at(cx - r, cy + k));
                path.cubic_bezier_to(at(cx, cy - r), at(cx - r, cy - k), at(cx - k, cy - r));
                path.cubic_bezier_to(at(cx + r, cy), at(cx + k, cy - r), at(cx + r, cy - k));
                path.close();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of a point at the end of each step of `ops`.
    fn ends(ops: &[Op]) -> Vec<(f32, f32)> {
        ops.iter()
            .filter_map(|op| match *op {
                M(x, y) | L(x, y) | Q(_, _, x, y) | C(_, _, _, _, x, y) => Some((x, y)),
                Z | Circle(..) => None,
            })
            .collect()
    }

    #[test]
    fn the_side_bar_glyphs_are_a_rounded_window_with_a_bar_near_one_side() {
        for (icon, near_left) in [(Icon::SidebarLeft, true), (Icon::SidebarRight, false)] {
            let ops = icon.ops();
            assert!(!ops.is_empty(), "{icon:?}");
            let points = ends(ops);
            assert!(
                points
                    .iter()
                    .all(|(x, y)| (0.0..=24.).contains(x) && (0.0..=24.).contains(y)),
                "{icon:?} stays on the grid"
            );
            // The frame is closed and has rounded corners (four curves).
            assert!(ops.contains(&Z), "{icon:?} is closed");
            assert_eq!(
                ops.iter().filter(|op| matches!(op, Q(..))).count(),
                4,
                "{icon:?} has four rounded corners"
            );
            // The bar: a vertical line that is the last stroke, after the frame.
            let n = ops.len();
            let (M(bx, top), L(bx2, bottom)) = (ops[n - 2], ops[n - 1]) else {
                panic!("{icon:?} ends with the bar");
            };
            assert_eq!(bx, bx2, "{icon:?}: the bar is vertical");
            assert!(bottom > top);
            let (left, right) = points.iter().fold((f32::MAX, f32::MIN), |(l, r), (x, _)| {
                (l.min(*x), r.max(*x))
            });
            let (to_left, to_right) = (bx - left, right - bx);
            if near_left {
                assert!(to_left < to_right / 2., "{icon:?}: {to_left} {to_right}");
            } else {
                assert!(to_right < to_left / 2., "{icon:?}: {to_left} {to_right}");
            }
        }
    }

    #[test]
    fn the_two_glyphs_are_mirror_images() {
        let mirror = |op: &Op| match *op {
            M(x, y) => M(24. - x, y),
            L(x, y) => L(24. - x, y),
            Q(a, b, x, y) => Q(24. - a, b, 24. - x, y),
            other => other,
        };
        let left: Vec<Op> = SIDEBAR_LEFT.iter().map(mirror).collect();
        assert_eq!(left, SIDEBAR_RIGHT);
    }

    /// The path the icon painter built before the cache: the reference the cached one must equal.
    fn reference(which: Icon, bounds: Bounds<Pixels>, stroke: f32) -> String {
        let ops = which.ops();
        let scale = f32::from(bounds.size.width) / 24.;
        let at =
            |x: f32, y: f32| point(bounds.left() + px(x * scale), bounds.top() + px(y * scale));
        let mut path = PathBuilder::stroke(px((stroke * scale).max(1.)));
        trace(&mut path, ops, at);
        format!("{:?}", path.build().ok())
    }

    /// The sizes and strokes the product draws icons with, one pair for each `icon(..)` call:
    /// the left panel's sections, rows, chevrons and tick (`left_panel/draw.rs`), the steppers,
    /// the text input's icon, the finder's rows and box, the history's rename mark and clock, and
    /// the panels' strips and controls.
    const USED: [(f32, f32); 12] = [
        (15., 1.8),
        (14., 1.8),
        (13., 2.),
        (14., 2.8),
        (12., 2.4),
        (11., 2.6),
        (12., 2.2),
        (14., 2.),
        (16., 1.8),
        (18., 2.),
        (14., 2.4),
        (15., 1.9),
    ];

    fn bounds_at(x: f32, y: f32, size: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), gpui::size(px(size), px(size)))
    }

    /// Where an icon can sit at a scale: on whole device pixels, which at scale 2 means halves.
    fn origins(scale: f32) -> [(f32, f32); 3] {
        [(0., 0.), (12.5, 40.5), (301., 77.)]
            .map(|(x, y)| ((x * scale).round() / scale, (y * scale).round() / scale))
    }

    #[test]
    fn every_icon_paints_the_same_path_as_before_the_cache_at_scale_1_and_2() {
        assert_eq!(
            Icon::ALL
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            Icon::ALL.len()
        );
        for scale in [1., 2.] {
            for which in Icon::ALL {
                for (size, stroke) in USED {
                    for (x, y) in origins(scale) {
                        let at = bounds_at(x, y, size);
                        let want = reference(which, at, stroke);
                        assert!(want.starts_with("Some(Path") && want.len() > 200, "{want}");
                        // The first call builds, the second is served from the cache.
                        for pass in 0..2 {
                            let got = format!("{:?}", icon_path(which, at, stroke));
                            assert_eq!(
                                got, want,
                                "{which:?} {size} {stroke} at {x},{y} scale {scale} pass {pass}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_same_icon_at_the_same_place_is_built_once() {
        stats::reset();
        let at = bounds_at(3., 4., 16.);
        let before = stats::builds();
        for _ in 0..10 {
            icon_path(Icon::Cloud, at, 1.8);
        }
        assert_eq!(stats::builds() - before, 1);
    }

    #[test]
    fn a_change_of_icon_size_stroke_or_place_is_a_new_path() {
        stats::reset();
        let at = bounds_at(3., 4., 16.);
        let before = stats::builds();
        icon_path(Icon::Cloud, at, 1.8);
        icon_path(Icon::Fetch, at, 1.8);
        icon_path(Icon::Cloud, bounds_at(3., 4., 14.), 1.8);
        icon_path(Icon::Cloud, at, 2.);
        icon_path(Icon::Cloud, bounds_at(3.5, 4., 16.), 1.8);
        icon_path(Icon::Cloud, bounds_at(3., 4.5, 16.), 1.8);
        assert_eq!(stats::builds() - before, 6);
    }

    #[test]
    fn the_cache_holds_a_bounded_number_of_paths_however_many_places_are_drawn() {
        stats::reset();
        let mut most = 0;
        for i in 0..1000 {
            icon_path(Icon::Branch, bounds_at(i as f32, 0., 14.), 1.8);
            most = most.max(stats::held());
            assert!(stats::held() <= stats::BOUND, "{} after {i}", stats::held());
        }
        // It does fill up to its bound: the bound is not met by caching nothing.
        assert_eq!(most, stats::BOUND);
    }

    /// The place `i` of a branch icon, for the generation tests.
    fn nth(i: usize) -> Bounds<Pixels> {
        bounds_at(i as f32, 0., 14.)
    }

    #[test]
    fn a_path_found_in_the_old_generation_is_moved_back_and_survives_the_next_swap() {
        stats::reset();
        let draw = |i| icon_path(Icon::Branch, nth(i), 1.8);
        // The young generation is full, one more path makes it the old one.
        for i in 0..GENERATION {
            draw(i);
        }
        draw(GENERATION);
        // Path 0 is only in the old generation now, and is found there, not built again.
        let built = stats::builds();
        draw(0);
        assert_eq!(
            stats::builds(),
            built,
            "not looked for in the old generation"
        );
        // Enough new paths to swap again: the old generation (that held 0 before) is dropped.
        for i in 10_000..10_000 + GENERATION {
            draw(i);
        }
        let built = stats::builds();
        draw(0);
        assert_eq!(
            stats::builds(),
            built,
            "not moved back to the young generation"
        );
        // A path nobody asked for since the first swap is gone.
        draw(1);
        assert_eq!(stats::builds(), built + 1);
    }

    #[test]
    fn a_screenful_of_icons_is_built_once_and_then_served_from_the_cache() {
        stats::reset();
        // 90 icons in view, drawn frame after frame (a tall branch list with chevrons).
        let frame = || {
            for i in 0..90 {
                icon_path(
                    Icon::ALL[i % Icon::ALL.len()],
                    bounds_at(0., 20. * i as f32, 14.),
                    1.8,
                );
            }
        };
        frame();
        let before = stats::builds();
        for _ in 0..5 {
            frame();
        }
        assert_eq!(stats::builds() - before, 0);
    }

    /// Where the element after an icon starts, in a row `row_w` wide: the icon's width, if it is
    /// as wide as asked, does not shrink and does not grow.
    fn left_of_what_follows(cx: &mut gpui::TestAppContext, row_w: f32, size: f32) -> f32 {
        use gpui::{InteractiveElement, ParentElement, Styled, div};
        let cx = &mut cx.add_empty_window();
        cx.draw(
            point(px(0.), px(0.)),
            gpui::size(px(500.), px(100.)),
            |_, _| {
                div()
                    .flex()
                    .w(px(row_w))
                    .child(icon(Icon::Cloud, size, 1.8, gpui::rgb(0xffffff)))
                    .child(
                        div()
                            .debug_selector(|| "after".into())
                            .flex_none()
                            .w(px(30.))
                            .h(px(5.)),
                    )
            },
        );
        f32::from(cx.debug_bounds("after").expect("drawn").left())
    }

    #[gpui::test]
    fn an_icon_is_as_wide_as_asked_in_a_wide_or_a_narrow_row(cx: &mut gpui::TestAppContext) {
        assert_eq!(left_of_what_follows(cx, 200., 16.), 16.);
        assert_eq!(left_of_what_follows(cx, 10., 16.), 16.);
        assert_eq!(left_of_what_follows(cx, 10., 11.), 11.);
    }
}
