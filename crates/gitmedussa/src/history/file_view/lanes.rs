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
use gitmedussa_core::{IdSet, ObjectId};
use gpui::App;
use std::collections::HashMap;
use std::rc::Rc;

/// Asks the graph for the lane colours (`0xRRGGBB`) of some commits; a commit without a lane is
/// not in the answer.
pub type LaneLookup = Rc<dyn Fn(&IdSet, &mut App) -> HashMap<ObjectId, u32>>;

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
    /// Rows were appended and some commit had no lane: those are asked for again.
    retry: bool,
    /// Some blamed commit has no lane yet.
    unresolved: bool,
    /// The graph's `generation` as last seen.
    generation: u32,
    /// The rows the graph had when it was last asked.
    asked_rows: u32,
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

    /// The graph said its rows changed (a `GraphEvent`): `generation` counts the loads that
    /// replaced the rows, `rows` is how many there are, `loading` whether more may come. A new
    /// generation asks for everything again. Rows that are only appended cannot change the lane of
    /// a row above them, so then only the commits without a lane are asked for, and only when
    /// the load is over or the rows grew by a quarter (at least 1,000): each ask is one pass over
    /// the table, and a load makes a great many events. True when a refresh is due.
    pub fn graph_event(&mut self, generation: u32, rows: u32, loading: bool) -> bool {
        if generation != self.generation {
            self.generation = generation;
            self.graph_changed = true;
            self.asked_rows = rows;
            return true;
        }
        if self.unresolved && rows > self.asked_rows {
            let step = (self.asked_rows / 4).max(1000);
            if !loading || rows >= self.asked_rows + step {
                self.retry = true;
                self.asked_rows = rows;
            }
        }
        self.retry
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
        if !(self.new_commits || self.graph_changed || self.retry) {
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
        } else if self.retry {
            old.retain(|_, colour| colour.is_some());
        }
        self.retry = false;
        self.new_commits = false;
        self.graph_changed = false;
        let ids: Vec<ObjectId> = (0..model.commit_count() as u32)
            .filter_map(|i| model.commit(i).map(|c| c.id))
            .collect();
        let missing: IdSet = ids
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
        self.unresolved = self.colours.values().any(Option::is_none);
    }
}
