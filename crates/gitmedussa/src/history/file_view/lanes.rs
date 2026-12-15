//! The colours of the gutter's bands: the lane the graph draws each blamed commit in.
//!
//! The File view does not know the graph. The window gives it a [`LaneLookup`] (a closure over
//! the page's graph, see `main_window/history_file_view.rs`), and tells it when the graph's rows
//! changed. The view keeps one small map, a colour or "no lane" per distinct blamed commit, and
//! fills it in [`Lanes::refresh`], at most once per frame, from the start of the frame:
//!
//! - when blame results arrived: only the commits that are new are asked for;
//! - when the graph changed (a load, a rebuild, hide, solo, show): the whole map is asked for
//!   again, so the bands follow the graph.
//!
//! A frame paints from the map by commit id: no scan, no lane replay in a frame. Memory is the
//! map, one entry per distinct blamed commit, and nothing proportional to the lines.

use gitmedussa_core::blame::BlameModel;
use gitmedussa_core::ObjectId;
use gpui::App;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Asks the graph for the lane colours (`0xRRGGBB`) of some commits; a commit without a lane is
/// not in the answer.
pub type LaneLookup = Rc<dyn Fn(&HashSet<ObjectId>, &mut App) -> HashMap<ObjectId, u32>>;

/// The band of a commit that has no lane: not in the loaded graph, hidden, or reached by no ref.
pub const NO_LANE_BAND: u32 = 0x9aa3b2;

/// The lane colours of the commits of one blame.
#[derive(Default)]
pub struct Lanes {
    lookup: Option<LaneLookup>,
    /// Per blamed commit: its lane colour, or `None` when the graph has no lane for it.
    colours: HashMap<ObjectId, Option<u32>>,
    /// Blame results arrived since the last refresh.
    new_commits: bool,
    /// The graph changed since the last refresh: every colour is asked for again.
    graph_changed: bool,
}

impl Lanes {
    /// Sets where the colours come from, and asks for all of them.
    pub fn set_lookup(&mut self, lookup: Option<LaneLookup>) {
        self.lookup = lookup;
        self.graph_changed = true;
    }

    /// Blame results arrived.
    pub fn commits_arrived(&mut self) {
        self.new_commits = true;
    }

    /// The graph's rows changed.
    pub fn graph_changed(&mut self) {
        self.graph_changed = true;
    }

    /// The band of `id`: its lane's colour, or grey.
    pub fn band(&self, id: &ObjectId) -> u32 {
        self.colours
            .get(id)
            .copied()
            .flatten()
            .unwrap_or(NO_LANE_BAND)
    }

    /// Brings the map up to date with `model` and the graph, if anything changed.
    pub fn refresh(&mut self, model: Option<&BlameModel>, cx: &mut App) {
        if !(self.new_commits || self.graph_changed) {
            return;
        }
        let Some(model) = model else {
            self.colours.clear();
            self.new_commits = false;
            self.graph_changed = false;
            return;
        };
        let Some(lookup) = self.lookup.clone() else {
            self.new_commits = false;
            self.graph_changed = false;
            return;
        };
        let mut old = std::mem::take(&mut self.colours);
        if self.graph_changed {
            old.clear();
        }
        self.new_commits = false;
        self.graph_changed = false;
        let ids: Vec<ObjectId> = (0..model.commit_count() as u32)
            .filter_map(|i| model.commit(i).map(|c| c.id))
            .collect();
        let missing: HashSet<ObjectId> = ids
            .iter()
            .filter(|id| !old.contains_key(*id))
            .copied()
            .collect();
        let found = if missing.is_empty() {
            HashMap::new()
        } else {
            lookup(&missing, cx)
        };
        self.colours = ids
            .into_iter()
            .map(|id| {
                let colour = match old.get(&id) {
                    Some(known) => *known,
                    None => found.get(&id).copied(),
                };
                (id, colour)
            })
            .collect();
    }
}
