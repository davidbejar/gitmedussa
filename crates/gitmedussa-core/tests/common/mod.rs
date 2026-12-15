//! Shared by the layout's integration tests: a seeded generator of synthetic histories, an
//! independent oracle that checks every drawn line against the ids, and width references.
#![allow(dead_code)]

use gitmedussa_core::{EdgeKind, GraphLayout, ObjectId, RowWindow};

pub mod hidden;

/// A small xorshift64* generator: deterministic for a seed, good enough for test data.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x2545_f491_4f6c_dd1d | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number in `0..bound` (`bound` > 0).
    pub fn below(&mut self, bound: usize) -> usize {
        (((self.next_u64() >> 32) * bound as u64) >> 32) as usize
    }

    /// True with probability `per_mille` / 1000.
    pub fn chance(&mut self, per_mille: usize) -> bool {
        self.below(1000) < per_mille
    }

    pub fn id(&mut self) -> ObjectId {
        let mut bytes = [0u8; 20];
        for chunk in bytes.chunks_mut(8) {
            let word = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&word[..chunk.len()]);
        }
        ObjectId::from_bytes(bytes)
    }
}

/// One commit in display order: its id and its parents, first parent first.
pub type Commit = (ObjectId, Vec<ObjectId>);

/// The shape of a generated history.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Number of commits.
    pub commits: usize,
    /// Branches alive at the same time (besides main), at the newest end of the history.
    pub branches: usize,
    /// When true, the number of live branches grows from 1 at the oldest commit to `branches`
    /// at the newest: the history narrows going down, the case where lines left far right look
    /// ragged.
    pub ramp: bool,
    /// Of every thousand branch ends, how many are abandoned without a merge (stale branches).
    pub stale_per_mille: usize,
    /// Of every thousand merges, how many are octopus merges (three to five parents).
    pub octopus_per_mille: usize,
    /// Of every thousand new branches, how many start from no parent (another root).
    pub root_per_mille: usize,
}

impl Shape {
    /// The benchmark shape: 100,000 commits, about 400 branches alive at once.
    pub fn large() -> Shape {
        Shape {
            commits: 100_000,
            branches: 400,
            ramp: false,
            stale_per_mille: 150,
            octopus_per_mille: 20,
            root_per_mille: 2,
        }
    }
}

/// Generates a history by simulating development oldest first (main plus live branches that
/// fork, get commits, merge into main or each other, sometimes octopus, sometimes abandoned,
/// now and then a new root), then returns it newest first: date order, children before parents.
pub fn generate(seed: u64, shape: Shape) -> Vec<Commit> {
    let mut rng = Rng::new(seed);
    // Creation order; parents as indices into it.
    let mut ids: Vec<ObjectId> = Vec::with_capacity(shape.commits);
    let mut parents: Vec<Vec<usize>> = Vec::with_capacity(shape.commits);
    fn commit(
        rng: &mut Rng,
        ids: &mut Vec<ObjectId>,
        parents: &mut Vec<Vec<usize>>,
        ps: Vec<usize>,
    ) -> usize {
        ids.push(rng.id());
        parents.push(ps);
        ids.len() - 1
    }
    macro_rules! commit {
        ($ps:expr) => {
            commit(&mut rng, &mut ids, &mut parents, $ps)
        };
    }
    let mut main = commit!(vec![]);
    // Heads of the live branches other than main.
    let mut live: Vec<usize> = Vec::new();
    while ids.len() < shape.commits {
        let done = ids.len() as f64 / shape.commits as f64;
        let target = if shape.ramp {
            1 + (shape.branches as f64 * done) as usize
        } else {
            shape.branches
        };
        let roll = rng.below(100);
        if roll < 8 && live.len() < target {
            // A new branch: from main mostly, else from another branch, now and then a root.
            let first = if rng.chance(shape.root_per_mille) {
                vec![]
            } else if live.is_empty() || rng.chance(700) {
                vec![main]
            } else {
                vec![live[rng.below(live.len())]]
            };
            let tip = commit!(first);
            live.push(tip);
        } else if roll < 16 && !live.is_empty() && live.len() + target / 10 >= target {
            let k = rng.below(live.len());
            if rng.chance(shape.stale_per_mille) {
                live.swap_remove(k);
                continue;
            }
            // A merge into main (mostly) or into another branch; sometimes an octopus.
            let merged = live.swap_remove(k);
            let mut ps = vec![merged];
            if rng.chance(shape.octopus_per_mille) {
                for _ in 0..2 + rng.below(3) {
                    if live.is_empty() {
                        break;
                    }
                    ps.push(live.swap_remove(rng.below(live.len())));
                }
            }
            if live.is_empty() || rng.chance(800) {
                ps.insert(0, main);
                main = commit!(ps);
            } else {
                let into = rng.below(live.len());
                ps.insert(0, live[into]);
                live[into] = commit!(ps);
            }
            // Now and then the merged branch goes on after the merge.
            if rng.chance(100) {
                let again = commit!(vec![merged]);
                live.push(again);
            }
        } else if roll < 18 && !live.is_empty() {
            // Main merged into a branch to bring it up to date.
            let k = rng.below(live.len());
            live[k] = commit!(vec![live[k], main]);
        } else if live.is_empty() || rng.chance(250) {
            main = commit!(vec![main]);
        } else {
            let k = rng.below(live.len());
            live[k] = commit!(vec![live[k]]);
        }
    }
    (0..ids.len())
        .rev()
        .map(|i| (ids[i], parents[i].iter().map(|&p| ids[p]).collect()))
        .collect()
}

/// Spoils a history the ways the contract allows: drops the oldest commits (a shallow clone),
/// adds parents that never arrive, repeats parents, makes commits name themselves, repeats
/// commits, and swaps neighbours so that a parent arrives before its child.
pub fn spoil(rng: &mut Rng, history: &mut Vec<Commit>) {
    let keep = history.len() - rng.below(history.len() / 10 + 1);
    history.truncate(keep);
    let n = history.len();
    for _ in 0..rng.below(n / 20 + 2) {
        let i = rng.below(n);
        match rng.below(5) {
            0 => {
                let id = rng.id();
                history[i].1.push(id);
            }
            1 => {
                if let Some(&p) = history[i].1.first() {
                    history[i].1.push(p);
                }
            }
            2 => {
                let me = history[i].0;
                history[i].1.insert(0, me);
            }
            3 => {
                let copy = history[i].clone();
                let at = i + rng.below(n - i);
                history.insert(at, copy);
            }
            _ => {
                if i + 1 < history.len() {
                    history.swap(i, i + 1);
                }
            }
        }
    }
}

/// Pushes every commit into `layout` in order.
pub fn push_all<L: GraphLayout + ?Sized>(layout: &mut L, history: &[Commit]) {
    for (id, parents) in history {
        layout.push_commit(*id, parents);
    }
}

/// Checks the drawn rows against the ids, independently of how the layout works: carries, per
/// lane, the parent id its line goes to and its colour, row by row, and checks that
///
/// * each line entering a node's row in a `ToNode` edge waits for that very commit, and each
///   line passing it by in a `Through` edge does not;
/// * a lane carries one line at a time (two lines in one lane must go to the same parent);
/// * the `FromNode` edges leave in parent order and every line keeps its colour; a node in a
///   lane whose line ends there straight has that line's colour, and so has its first-parent
///   line;
/// * so the lines open below the last row go to parents that never arrived below their child.
///
/// Folded lanes break the one-line-per-lane rule, so it is for layouts with room enough.
pub fn oracle(window: &RowWindow, history: &[Commit]) -> Result<(), String> {
    assert_eq!(window.len(), history.len());
    let mut lanes: Vec<Option<(ObjectId, u8)>> = Vec::new();
    let mut next: Vec<Option<(ObjectId, u8)>> = Vec::new();
    for (r, (row, (id, parents))) in window.iter().zip(history).enumerate() {
        next.clear();
        next.resize(lanes.len().max(row.width() as usize), None);
        let fail = |what: String| Err(format!("row {r}: {what}"));
        let mut entered = vec![false; lanes.len()];
        let mut from_node = 0;
        for e in row.edges {
            let (a, b) = (e.from_lane as usize, e.to_lane as usize);
            match e.kind {
                EdgeKind::Through | EdgeKind::ToNode => {
                    let Some(Some((target, color))) = lanes.get(a).copied() else {
                        return fail(format!("{e:?} enters an empty lane"));
                    };
                    if std::mem::replace(&mut entered[a], true) {
                        return fail(format!("two edges enter lane {a}"));
                    }
                    if color != e.color {
                        return fail(format!("{e:?} changes the colour {color}"));
                    }
                    let ends = e.kind == EdgeKind::ToNode;
                    if ends != (target == *id) {
                        return fail(format!("{e:?} carries a line to {target:?}"));
                    }
                    if ends && e.is_straight() && row.node_color != color {
                        return fail("the node differs from its own lane's colour".into());
                    }
                    if !ends {
                        if next[b].is_some_and(|(t, _)| t != target) {
                            return fail(format!("two lines meet in lane {b}"));
                        }
                        next[b] = Some((target, color));
                    }
                }
                EdgeKind::FromNode => {
                    let Some(&parent) = parents.get(from_node) else {
                        return fail("more lines leave the node than it has parents".into());
                    };
                    if from_node == 0 && (e.color != row.node_color || !e.is_straight()) {
                        return fail("the first parent's line is not the node's own".into());
                    }
                    from_node += 1;
                    match next[b] {
                        Some((t, c)) if t == parent && c == e.color => {}
                        Some(_) => return fail(format!("{e:?} joins another line")),
                        None => next[b] = Some((parent, e.color)),
                    }
                }
            }
        }
        // A line passing by never runs in the node's lane (it would read as passing through
        // the node), and a line leaving the node sideways never takes a lane where a line
        // entered it in this row (it would read as one line passing the node).
        let node = row.node_lane;
        for e in row.edges {
            if e.kind == EdgeKind::Through && (e.from_lane == node || e.to_lane == node) {
                return fail(format!("{e:?} passes through the node's lane"));
            }
            if e.kind == EdgeKind::FromNode && e.to_lane != node {
                let reused = row
                    .edges
                    .iter()
                    .any(|i| i.kind == EdgeKind::ToNode && i.from_lane == e.to_lane);
                if reused {
                    return fail(format!("{e:?} leaves into a lane that ends here"));
                }
            }
        }
        if from_node != parents.len() {
            return fail(format!(
                "{from_node} lines leave for {} parents",
                parents.len()
            ));
        }
        if let Some(a) = (0..lanes.len()).find(|&a| lanes[a].is_some() && !entered[a]) {
            return fail(format!("the line in lane {a} stops"));
        }
        std::mem::swap(&mut lanes, &mut next);
    }
    // Whatever is still open goes to a commit that never came below its child: a line is never
    // passed by its own commit (checked above), so it is one that is not in the history at all
    // or came above its child.
    Ok(())
}

/// Widths per row of a layout of `history`, by rows (the highest lane touched, plus one).
pub fn widths<L: GraphLayout + ?Sized>(layout: &mut L) -> Vec<u32> {
    let mut window = RowWindow::new();
    let mut out = Vec::with_capacity(layout.row_count() as usize);
    let mut start = 0;
    while start < layout.row_count() {
        layout.fill_window(start..start + 4096, &mut window);
        out.extend(window.iter().map(|r| r.width()));
        start += 4096;
    }
    out
}

/// Per row: the number of distinct lines open across the row (the most at its top edge, its
/// node, or its bottom edge). No layout without folding can be narrower than this.
pub fn open_lines(history: &[Commit]) -> Vec<u32> {
    let mut waiting: std::collections::HashMap<ObjectId, u32> = Default::default();
    let mut open = 0u32;
    history
        .iter()
        .map(|(id, parents)| {
            let top = open;
            let ending = waiting.remove(id).unwrap_or(0);
            open -= ending;
            let mut first = true;
            let mut opened: Vec<ObjectId> = Vec::new();
            for p in parents {
                // Like any sensible layout, a merge line shares a lane with a line already
                // waiting for the same parent; each first-parent line is a line of its own.
                let joinable = !first && !opened.contains(p) && waiting.contains_key(p);
                if !joinable {
                    *waiting.entry(*p).or_insert(0) += 1;
                    open += 1;
                    opened.push(*p);
                }
                first = false;
            }
            top.max(open).max(1)
        })
        .collect()
}

/// Per row: the width of the naive layout that never reuses a lane and never compacts (every
/// new line takes a new lane number), with the same lines as above.
pub fn naive_widths(history: &[Commit]) -> Vec<u32> {
    let mut waiting: std::collections::HashMap<ObjectId, Vec<u32>> = Default::default();
    let mut open: std::collections::BTreeMap<u32, u32> = Default::default();
    let mut next_lane = 0u32;
    fn take(open: &mut std::collections::BTreeMap<u32, u32>, next_lane: &mut u32) -> u32 {
        *next_lane += 1;
        *open.entry(*next_lane - 1).or_insert(0) += 1;
        *next_lane - 1
    }
    history
        .iter()
        .map(|(id, parents)| {
            let top = open.keys().next_back().map_or(0, |&l| l + 1);
            let ended = waiting.remove(id).unwrap_or_default();
            let node = ended.iter().copied().min();
            for lane in &ended {
                let count = open.get_mut(lane).unwrap();
                *count -= 1;
                if *count == 0 {
                    open.remove(lane);
                }
            }
            let node = match (node, parents.is_empty()) {
                (Some(lane), false) => {
                    *open.entry(lane).or_insert(0) += 1;
                    lane
                }
                (Some(lane), true) => lane,
                (None, false) => take(&mut open, &mut next_lane),
                (None, true) => {
                    next_lane += 1;
                    next_lane - 1
                }
            };
            if let Some(p) = parents.first() {
                waiting.entry(*p).or_default().push(node);
            }
            for p in parents.iter().skip(1) {
                let lane = match waiting.get(p).and_then(|l| l.first()) {
                    Some(&lane) => lane,
                    None => {
                        let lane = take(&mut open, &mut next_lane);
                        waiting.entry(*p).or_default().push(lane);
                        lane
                    }
                };
                let _ = lane;
            }
            let bottom = open.keys().next_back().map_or(0, |&l| l + 1);
            top.max(bottom).max(node + 1)
        })
        .collect()
}

/// The largest value and the mean.
pub fn max_and_mean(values: &[u32]) -> (u32, f64) {
    let max = values.iter().copied().max().unwrap_or(0);
    let mean = values.iter().map(|&v| f64::from(v)).sum::<f64>() / values.len().max(1) as f64;
    (max, mean)
}
