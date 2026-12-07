//! [`LaneLayout`], the incremental lane layout. See the [module documentation](super).

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::ops::Range;

use crate::commit::RowIndex;
use crate::graph::{ColorIndex, Edge, GraphLayout, RowWindow, MAX_LANE};
use crate::oid::ObjectId;

/// The number of colour indices the layout uses: it emits `0..LANE_COLORS`. The mockup's palette
/// has eight lane colours; a view whose palette has at least this many keeps neighbouring lines
/// apart, as the layout intends.
pub const LANE_COLORS: u8 = 8;

/// The incremental lane layout of the commit graph. See the [module documentation](super) for
/// the lane rules and the memory and time figures.
///
/// Internally a line lives in a *slot*; the lane drawn is the slot number, folded into the
/// highest lane allowed ([`MAX_LANE`] unless set lower) when there are more slots than lanes.
#[derive(Debug)]
pub struct LaneLayout {
    rows: RowIndex,
    max_width: u32,
    max_lane: u16,
    /// Which slots wait for which commit: the push side only (replay never sees ids).
    waiting: Waiting,
    /// The lane state after the last pushed row.
    state: LaneState,
    /// The encoded lane changes of every row, in order: the layout's persistent memory.
    stream: Vec<u8>,
    /// Rows between two checkpoints.
    interval: RowIndex,
    /// The lane state before every `interval`th row, starting with row 0.
    checkpoints: Vec<Checkpoint>,
    /// The checkpoints' slot colours, one after the other.
    checkpoint_colors: Vec<u8>,
    /// Scratch: the lane changes of the row being pushed or replayed.
    ops: RowOps,
    /// Scratch: the edges of the row being emitted.
    edges: Vec<Edge>,
    /// The replay cursor of `fill_window`: the lane state before row `replay_row`, whose lane
    /// changes start at `replay_pos` in `stream`.
    replay: LaneState,
    replay_row: RowIndex,
    replay_pos: usize,
    /// Rows replayed by `fill_window` so far, emitted or not (for tests and measurements).
    replayed: u64,
    /// The rows no row above names as a parent, in row order (see [`LaneLayout::tips`]).
    tips: Vec<RowIndex>,
}

impl Default for LaneLayout {
    fn default() -> LaneLayout {
        LaneLayout::new()
    }
}

impl LaneLayout {
    /// An empty layout.
    pub fn new() -> LaneLayout {
        LaneLayout {
            rows: 0,
            max_width: 0,
            max_lane: MAX_LANE,
            waiting: Waiting::default(),
            state: LaneState::default(),
            stream: Vec::new(),
            interval: DEFAULT_CHECKPOINT_INTERVAL,
            checkpoints: Vec::new(),
            checkpoint_colors: Vec::new(),
            ops: RowOps::default(),
            edges: Vec::new(),
            replay: LaneState::default(),
            replay_row: 0,
            replay_pos: 0,
            replayed: 0,
            tips: Vec::new(),
        }
    }

    /// Sets the highest lane drawn (at most [`MAX_LANE`]); lines past it fold into it. For tests
    /// and for a view that wants a cap. Ignored once a commit has been pushed (rows never
    /// change).
    pub fn with_max_lane(mut self, max_lane: u16) -> LaneLayout {
        if self.rows == 0 {
            self.max_lane = max_lane.min(MAX_LANE);
        }
        self
    }

    /// Sets the distance in rows between two checkpoints of the lane state (at least 1). Ignored
    /// once a commit has been pushed.
    pub fn with_checkpoint_interval(mut self, rows: RowIndex) -> LaneLayout {
        if self.rows == 0 {
            self.interval = rows.max(1);
        }
        self
    }

    /// Keeps the lane state before the next row, when that row starts an interval.
    fn checkpoint(&mut self) {
        if !self.rows.is_multiple_of(self.interval) {
            return;
        }
        self.checkpoints.push(Checkpoint {
            stream_pos: self.stream.len(),
            colors_start: self.checkpoint_colors.len(),
            prev_node: self.state.prev_node,
            next_color: self.state.next_color,
            width_before: self.max_width.min(u32::from(u16::MAX)) as u16,
        });
        self.checkpoint_colors.extend_from_slice(&self.state.colors);
    }

    /// Moves the replay cursor to the checkpoint at or before `row`.
    fn restore(&mut self, row: RowIndex) {
        let index = (row / self.interval) as usize;
        let checkpoint = &self.checkpoints[index];
        let colors_end = self
            .checkpoints
            .get(index + 1)
            .map_or(self.checkpoint_colors.len(), |next| next.colors_start);
        self.replay
            .restore(&self.checkpoint_colors[checkpoint.colors_start..colors_end]);
        self.replay.prev_node = checkpoint.prev_node;
        self.replay.next_color = checkpoint.next_color;
        self.replay_row = index as RowIndex * self.interval;
        self.replay_pos = checkpoint.stream_pos;
    }

    /// The rows whose commit no row above names as a parent: the tips of the history loaded so
    /// far, in row order. A refresh compares them with the refs (see
    /// `refresh::rows_match_refs`). Hundreds of rows, not one entry per commit.
    pub fn tips(&self) -> &[RowIndex] {
        &self.tips
    }

    /// The widest row among the rows `0..=row`, in lanes (0 for an empty layout; a row past the
    /// last is the last).
    ///
    /// Exact: the widest row before the checkpoint at or before `row` (kept in the checkpoint),
    /// and the widest of the rows from there to `row`, replayed (fewer rows than the checkpoint
    /// interval, 256 by default: some 25 microseconds). Nothing is kept per commit for it. Rows
    /// never change, so the answer for a row never changes either.
    pub fn max_width_through(&mut self, row: RowIndex) -> u32 {
        if self.rows == 0 {
            return 0;
        }
        let row = row.min(self.rows - 1);
        let index = (row / self.interval) as usize;
        let start = index as RowIndex * self.interval;
        let before = u32::from(self.checkpoints[index].width_before);
        let mut window = RowWindow::new();
        self.fill_window(start..row + 1, &mut window);
        before.max(window.max_width())
    }

    /// What the layout holds on the heap, in bytes. See [`LayoutMemory`].
    pub fn memory(&self) -> LayoutMemory {
        let waiting = &self.waiting;
        let map = waiting.heads.capacity() * (std::mem::size_of::<(IdKey, u32)>() + 1);
        let checkpoints = self.checkpoints.capacity() * std::mem::size_of::<Checkpoint>()
            + self.checkpoint_colors.capacity();
        LayoutMemory {
            encoded_rows: self.stream.len(),
            checkpoints,
            persistent: self.stream.capacity() + checkpoints,
            working: map
                + waiting.next.capacity() * 4
                + waiting.first_parent.capacity()
                + self.state.heap_bytes()
                + self.replay.heap_bytes()
                + (self.ops.ends.capacity() + self.ops.extras.capacity()) * 4
                + self.edges.capacity() * std::mem::size_of::<Edge>(),
        }
    }

    /// Works out the lane changes of the next row from the ids: which slots end at the node,
    /// where the node goes and where its parents' lines go.
    fn plan_row(&mut self, id: ObjectId, parents: &[ObjectId]) {
        let ops = &mut self.ops;
        ops.clear();
        // Every line waiting for this commit ends at its node; this happens before the parents
        // are registered, so a commit that names itself as a parent does not swallow its line.
        match self.waiting.take(id, &mut ops.ends) {
            Some(node) => {
                ops.node = node;
                ops.node_waited = true;
                ops.ends.retain(|&slot| slot != node);
                ops.ends.sort_unstable();
            }
            // A branch tip: the leftmost free slot.
            None => ops.node = self.state.leftmost_free(),
        }
        let Some((&first, extra)) = parents.split_first() else {
            return;
        };
        ops.continues = true;
        self.waiting.add(first, ops.node, true);
        for &parent in extra {
            // A line opened in this row is never joined: a repeated parent is a new line.
            let node = ops.node;
            let opened = |slot: u32| slot == node || ops.extras.contains(&slot);
            let slot = match self.waiting.nearest(parent, node, opened) {
                // The line to this parent joins a line that already waits for it.
                Some(slot) => slot,
                None => {
                    let slot = self.state.nearest_free(node, opened);
                    self.waiting.add(parent, slot, false);
                    slot
                }
            };
            ops.extras.push(slot);
        }
    }
}

impl GraphLayout for LaneLayout {
    fn push_commit(&mut self, id: ObjectId, parents: &[ObjectId]) -> RowIndex {
        self.checkpoint();
        self.plan_row(id, parents);
        if !self.ops.node_waited {
            self.tips.push(self.rows);
        }
        self.ops.encode(self.state.prev_node, &mut self.stream);
        let (_, width) = apply(&mut self.state, &self.ops, self.max_lane, None);
        self.max_width = self.max_width.max(width);
        self.rows += 1;
        self.rows - 1
    }

    fn row_count(&self) -> RowIndex {
        self.rows
    }

    fn max_width(&self) -> u32 {
        self.max_width
    }

    fn fill_window(&mut self, range: Range<RowIndex>, out: &mut RowWindow) {
        out.clear();
        let end = range.end.min(self.rows);
        let start = range.start;
        if start >= end {
            return;
        }
        // Go on from the last window when that is no further back than the checkpoint.
        let checkpoint_row = start - start % self.interval;
        if self.replay_row > start || self.replay_row < checkpoint_row {
            self.restore(start);
        }
        while self.replay_row < end {
            self.ops
                .decode(&self.stream, &mut self.replay_pos, self.replay.prev_node);
            if self.replay_row < start {
                apply(&mut self.replay, &self.ops, self.max_lane, None);
            } else {
                self.edges.clear();
                let (color, _) = apply(
                    &mut self.replay,
                    &self.ops,
                    self.max_lane,
                    Some(&mut self.edges),
                );
                out.push_row(
                    fold(self.ops.node, self.max_lane),
                    color,
                    !self.ops.extras.is_empty(),
                    &self.edges,
                );
            }
            self.replay_row += 1;
            self.replayed += 1;
        }
    }
}

/// The heap bytes of a [`LaneLayout`], from [`LaneLayout::memory`]. Allocated capacity unless
/// said otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutMemory {
    /// The encoded lane changes of all rows (length: what the rows really take).
    pub encoded_rows: usize,
    /// The checkpoints and their slot colours.
    pub checkpoints: usize,
    /// Everything that grows with the number of rows: the encoded rows' allocation plus the
    /// checkpoints.
    pub persistent: usize,
    /// The working state, which grows with the number of lines open at once, not with rows:
    /// the id index (an estimate for its hash map: entries plus one control byte each), the lane
    /// state for pushing and for replay, and scratch buffers.
    pub working: usize,
}

/// The default distance in rows between two checkpoints. See the module documentation for the
/// measurements behind it.
pub const DEFAULT_CHECKPOINT_INTERVAL: RowIndex = 256;

/// The lane state before a row that starts a checkpoint interval.
#[derive(Clone, Copy, Debug)]
struct Checkpoint {
    /// Where the interval's first row starts in the stream.
    stream_pos: usize,
    /// Where its slot colours start in the colour arena (they end where the next ones start).
    colors_start: usize,
    prev_node: u32,
    next_color: ColorIndex,
    /// The widest row among the rows before this one, in lanes.
    width_before: u16,
}

/// The lane drawn for a slot: slots past the highest lane fold into it.
fn fold(slot: u32, max_lane: u16) -> u16 {
    slot.min(u32::from(max_lane)) as u16
}

/// Applies one row's lane changes to `state`, and appends the row's edges to `emit` when given.
/// Returns the node's colour and the row's width in lanes.
///
/// This is the only code that changes lane state, for both `push_commit` and the replay of
/// `fill_window`, so a replayed row is the row that was pushed. It reads nothing but `state` and
/// `ops`; everything it reads is in a checkpoint.
fn apply(
    state: &mut LaneState,
    ops: &RowOps,
    max_lane: u16,
    mut emit: Option<&mut Vec<Edge>>,
) -> (ColorIndex, u32) {
    let node = ops.node;
    let lane = |slot: u32| fold(slot, max_lane);
    let width_before = state.len();
    // A node in a waiting line takes the line's colour; a branch tip gets a new one.
    let color = if ops.node_waited {
        state.color(node)
    } else {
        state.pick_color(node, None)
    };
    // The lines ending at the node free their slots (a free slot keeps its colour bits).
    if ops.node_waited {
        state.release(node);
    }
    for &slot in &ops.ends {
        state.release(slot);
    }
    if let Some(edges) = emit.as_deref_mut() {
        // The lines that pass by are now exactly the occupied slots. This loop is most of a
        // window fill's time, so it is branch-free: it writes every slot and keeps the occupied.
        let start = edges.len();
        edges.resize(start + state.colors.len(), Edge::through(0, 0, 0));
        let mut kept = start;
        for (slot, &c) in (0u32..).zip(&state.colors) {
            edges[kept] = Edge::through(lane(slot), lane(slot), c);
            kept += usize::from(c & FREE == 0);
        }
        edges.truncate(kept);
        if ops.node_waited {
            edges.push(Edge::to_node(lane(node), lane(node), color));
        }
        for &slot in &ops.ends {
            edges.push(Edge::to_node(lane(slot), lane(node), state.color(slot)));
        }
    }
    if ops.continues {
        state.occupy(node, color);
        if let Some(edges) = emit.as_deref_mut() {
            edges.push(Edge::from_node(lane(node), lane(node), color));
        }
    }
    for &slot in &ops.extras {
        // A line to an extra parent joins the line already in its slot, or opens one there.
        let line = if state.is_free(slot) {
            let new = state.pick_color(slot, Some(color));
            state.occupy(slot, new);
            new
        } else {
            state.color(slot)
        };
        if let Some(edges) = emit.as_deref_mut() {
            edges.push(Edge::from_node(lane(node), lane(slot), line));
        }
    }
    state.trim();
    state.prev_node = node;
    let width = width_before.max(state.len()).max(node + 1);
    (color, width.min(u32::from(max_lane) + 1))
}

/// Set on the colour byte of a free slot; the low bits keep the colour of its last line.
const FREE: u8 = 0x80;
/// The colour byte of a slot that never had a line (free, and no colour matches it).
const NEVER: u8 = 0xFF;

/// The lane state between two rows: one colour byte per slot up to the highest occupied one.
/// Everything [`apply`] reads, so it is what a checkpoint stores.
#[derive(Clone, Debug, Default)]
struct LaneState {
    /// Per slot: the colour of its line, or `FREE` plus the colour of its last line.
    colors: Vec<u8>,
    /// One bit per slot below `colors.len()`, set when the slot is free.
    free: Vec<u64>,
    /// The node slot of the last row (the next row's node is encoded relative to it).
    prev_node: u32,
    /// Where the colour rotation goes on (the next new line tries this colour first).
    next_color: ColorIndex,
}

impl LaneState {
    /// Takes the slot colours of a checkpoint and rebuilds the free bits from them.
    fn restore(&mut self, colors: &[u8]) {
        self.colors.clear();
        self.colors.extend_from_slice(colors);
        self.free.clear();
        self.free.resize(colors.len().div_ceil(64), 0);
        for (slot, &c) in colors.iter().enumerate() {
            if c & FREE != 0 {
                self.free[slot / 64] |= 1 << (slot % 64);
            }
        }
    }

    fn heap_bytes(&self) -> usize {
        self.colors.capacity() + self.free.capacity() * 8
    }

    /// Slots up to the highest occupied one, plus one.
    fn len(&self) -> u32 {
        self.colors.len() as u32
    }

    fn is_free(&self, slot: u32) -> bool {
        self.colors
            .get(slot as usize)
            .is_none_or(|&c| c & FREE != 0)
    }

    fn color(&self, slot: u32) -> ColorIndex {
        self.colors[slot as usize] & !FREE
    }

    fn set_free_bit(&mut self, slot: u32, free: bool) {
        let (word, bit) = ((slot / 64) as usize, slot % 64);
        if word >= self.free.len() {
            self.free.resize(word + 1, 0);
        }
        if free {
            self.free[word] |= 1 << bit;
        } else {
            self.free[word] &= !(1 << bit);
        }
    }

    fn occupy(&mut self, slot: u32, color: ColorIndex) {
        while self.len() <= slot {
            let new = self.len();
            self.colors.push(NEVER);
            self.set_free_bit(new, true);
        }
        self.colors[slot as usize] = color;
        self.set_free_bit(slot, false);
    }

    fn release(&mut self, slot: u32) {
        self.colors[slot as usize] |= FREE;
        self.set_free_bit(slot, true);
    }

    /// Drops the free slots above the highest occupied one.
    fn trim(&mut self) {
        while self.colors.last().is_some_and(|&c| c & FREE != 0) {
            let last = self.len() - 1;
            self.set_free_bit(last, false);
            self.colors.pop();
        }
        self.free.truncate(self.colors.len().div_ceil(64));
    }

    /// The colour for a new line in `slot`: the next colour in rotation that differs from the
    /// lines in the slots on either side, from the line that last used this slot, and from
    /// `avoid` (a merge line differs from its node).
    fn pick_color(&mut self, slot: u32, avoid: Option<ColorIndex>) -> ColorIndex {
        let at = |s: u32| self.colors.get(s as usize).copied();
        let left = slot.checked_sub(1).and_then(at).filter(|c| c & FREE == 0);
        let right = at(slot + 1).filter(|c| c & FREE == 0);
        let last = at(slot).map(|c| c & !FREE);
        let clashes = |c: ColorIndex| {
            left == Some(c) || right == Some(c) || last == Some(c) || avoid == Some(c)
        };
        let color = (0..LANE_COLORS)
            .map(|k| (self.next_color + k) % LANE_COLORS)
            .find(|&c| !clashes(c))
            .unwrap_or(self.next_color);
        self.next_color = (color + 1) % LANE_COLORS;
        color
    }

    /// The highest free slot below `slot`, if any.
    fn free_below(&self, slot: u32) -> Option<u32> {
        let slot = slot.min(self.len());
        if slot == 0 {
            return None;
        }
        let last = slot - 1;
        let mut word = (last / 64) as usize;
        let mut mask = u64::MAX >> (63 - last % 64);
        loop {
            let bits = self.free[word] & mask;
            if bits != 0 {
                return Some(word as u32 * 64 + 63 - bits.leading_zeros());
            }
            if word == 0 {
                return None;
            }
            word -= 1;
            mask = u64::MAX;
        }
    }

    /// The lowest free slot above `slot` (past the end when none is free below it).
    fn free_above(&self, slot: u32) -> u32 {
        let first = slot + 1;
        if first >= self.len() {
            return first;
        }
        let mut word = (first / 64) as usize;
        let mut mask = u64::MAX << (first % 64);
        while word < self.free.len() {
            let bits = self.free[word] & mask;
            if bits != 0 {
                return word as u32 * 64 + bits.trailing_zeros();
            }
            word += 1;
            mask = u64::MAX;
        }
        self.len()
    }

    /// The free slot that a line leaving the node in `node` reaches by crossing the fewest
    /// occupied slots: the nearest free slot on the left, or on the right (possibly a new slot
    /// past the end), the left one on a tie. Slots for which `taken` is true are skipped.
    fn nearest_free(&self, node: u32, taken: impl Fn(u32) -> bool) -> u32 {
        let mut left = self.free_below(node);
        while let Some(slot) = left.filter(|&s| taken(s)) {
            left = self.free_below(slot);
        }
        let mut right = self.free_above(node);
        while taken(right) {
            right = self.free_above(right);
        }
        match left {
            // Every slot between a nearest free slot and the node is occupied (or taken in this
            // row), so the distance measures the lines crossed.
            Some(left) if node - left <= right - node => left,
            _ => right,
        }
    }

    /// The leftmost free slot (the first one past the end when none is free).
    fn leftmost_free(&self) -> u32 {
        self.free
            .iter()
            .position(|&w| w != 0)
            .map_or(self.len(), |word| {
                word as u32 * 64 + self.free[word].trailing_zeros()
            })
    }
}

/// The lane changes one row makes: the per-row input that replay needs (no ids).
#[derive(Clone, Debug, Default)]
struct RowOps {
    /// The node's slot.
    node: u32,
    /// True when a line waited in the node's slot (it ends at the node).
    node_waited: bool,
    /// True when the first parent's line starts at the node, in its slot.
    continues: bool,
    /// The other slots whose lines end at the node, ascending.
    ends: Vec<u32>,
    /// The slots of the lines to the second and later parents, in parent order.
    extras: Vec<u32>,
}

impl RowOps {
    fn clear(&mut self) {
        self.node = 0;
        self.node_waited = false;
        self.continues = false;
        self.ends.clear();
        self.extras.clear();
    }

    /// Appends the row to `out`: a flag byte, then varints. A row in the same slot as the row
    /// above with one line in and one out (most rows) is the flag byte alone.
    ///
    /// Flag bits: 0 the node waited; 1 the first parent continues; 2-3 the number of other ends
    /// (3: a count follows); 4-5 the number of extra parents (3: a count follows); 6 the node is
    /// in the previous node's slot (else its offset follows).
    fn encode(&self, prev_node: u32, out: &mut Vec<u8>) {
        let same = self.node == prev_node;
        let flags = u8::from(self.node_waited)
            | u8::from(self.continues) << 1
            | (self.ends.len().min(3) as u8) << 2
            | (self.extras.len().min(3) as u8) << 4
            | u8::from(same) << 6;
        out.push(flags);
        if !same {
            put_varint(out, zigzag(self.node, prev_node));
        }
        for list in [&self.ends, &self.extras] {
            if list.len() >= 3 {
                put_varint(out, list.len() as u64);
            }
            for &slot in list {
                put_varint(out, zigzag(slot, self.node));
            }
        }
    }

    /// Reads one row written by [`RowOps::encode`] at `pos`, and moves `pos` past it.
    fn decode(&mut self, stream: &[u8], pos: &mut usize, prev_node: u32) {
        self.clear();
        let flags = stream[*pos];
        *pos += 1;
        self.node_waited = flags & 1 != 0;
        self.continues = flags & 2 != 0;
        self.node = if flags & 64 != 0 {
            prev_node
        } else {
            unzigzag(get_varint(stream, pos), prev_node)
        };
        let node = self.node;
        for (list, count) in [
            (&mut self.ends, (flags >> 2) & 3),
            (&mut self.extras, (flags >> 4) & 3),
        ] {
            let count = if count == 3 {
                get_varint(stream, pos)
            } else {
                u64::from(count)
            };
            for _ in 0..count {
                list.push(unzigzag(get_varint(stream, pos), node));
            }
        }
    }
}

/// `slot - base` as a zigzag number (small offsets either way are small numbers).
fn zigzag(slot: u32, base: u32) -> u64 {
    let d = i64::from(slot) - i64::from(base);
    ((d << 1) ^ (d >> 63)) as u64
}

fn unzigzag(z: u64, base: u32) -> u32 {
    let d = (z >> 1) as i64 ^ -((z & 1) as i64);
    (i64::from(base) + d) as u32
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn get_varint(stream: &[u8], pos: &mut usize) -> u64 {
    let mut v = 0u64;
    let mut shift = 0;
    loop {
        let b = stream[*pos];
        *pos += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return v;
        }
        shift += 7;
    }
}

/// The push side's index from a parent id to the slots whose lines wait for it.
#[derive(Debug, Default)]
struct Waiting {
    /// The first slot waiting for each id.
    heads: HashMap<IdKey, u32, BuildHasherDefault<IdHasher>>,
    /// Per slot: the next slot waiting for the same id, or `NO_SLOT`.
    next: Vec<u32>,
    /// Per slot: true when its line came from a child's first parent (its branch continues).
    first_parent: Vec<bool>,
}

const NO_SLOT: u32 = u32::MAX;

impl Waiting {
    /// Registers that the line in `slot` waits for `id`.
    fn add(&mut self, id: ObjectId, slot: u32, first_parent: bool) {
        let i = slot as usize;
        if self.next.len() <= i {
            self.next.resize(i + 1, NO_SLOT);
            self.first_parent.resize(i + 1, false);
        }
        self.first_parent[i] = first_parent;
        self.next[i] = self.heads.insert(IdKey(id), slot).unwrap_or(NO_SLOT);
    }

    /// The slot waiting for `id` that is nearest to `node`, skipping slots for which `skip` is
    /// true; the left one on a tie.
    fn nearest(&self, id: ObjectId, node: u32, skip: impl Fn(u32) -> bool) -> Option<u32> {
        let mut slot = *self.heads.get(&IdKey(id))?;
        let mut best: Option<(u32, u32)> = None;
        while slot != NO_SLOT {
            let key = (slot.abs_diff(node), slot);
            if !skip(slot) && best.is_none_or(|b| key < b) {
                best = Some(key);
            }
            slot = self.next[slot as usize];
        }
        best.map(|(_, slot)| slot)
    }

    /// Removes every slot waiting for `id` into `slots`, and returns the one the node takes: the
    /// leftmost that came from a first parent, else the leftmost.
    fn take(&mut self, id: ObjectId, slots: &mut Vec<u32>) -> Option<u32> {
        let mut slot = self.heads.remove(&IdKey(id))?;
        let mut best: Option<(bool, u32)> = None;
        while slot != NO_SLOT {
            slots.push(slot);
            let key = (!self.first_parent[slot as usize], slot);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
            slot = self.next[slot as usize];
        }
        best.map(|(_, slot)| slot)
    }
}

/// An object id as a hash key, hashed by its first eight bytes (an object id is already a
/// uniform hash, so nothing more is needed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct IdKey(ObjectId);

impl Hash for IdKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let bytes = self.0.as_bytes();
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes[..8]);
        state.write_u64(u64::from_le_bytes(word));
    }
}

/// Mixes the one `u64` an [`IdKey`] writes (a multiply spreads ids that differ in few bits).
#[derive(Debug, Default)]
struct IdHasher(u64);

impl Hasher for IdHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn write_u64(&mut self, n: u64) {
        let x = (self.0 ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = x ^ (x >> 29);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn the_tips_are_the_rows_no_row_above_names_as_a_parent() {
        let mut layout = LaneLayout::new();
        // 5 merges 4 and 3; 2 is a branch of its own; 4 and 3 both come from 1.
        for (id, parents) in [
            (5, vec![4, 3]),
            (2, vec![1]),
            (4, vec![1]),
            (3, vec![1]),
            (1, vec![]),
            (9, vec![]),
        ] {
            let parents: Vec<ObjectId> = parents.into_iter().map(oid).collect();
            layout.push_commit(oid(id), &parents);
        }
        assert_eq!(layout.tips(), &[0, 1, 5]);
        assert_eq!(LaneLayout::new().tips(), &[] as &[RowIndex]);
    }

    #[test]
    fn a_repeated_commit_is_a_tip_again() {
        let mut layout = LaneLayout::new();
        layout.push_commit(oid(1), &[]);
        layout.push_commit(oid(1), &[]);
        assert_eq!(layout.tips(), &[0, 1]);
    }
    use crate::graph::{EdgeKind, GraphRow};
    use crate::layout::check_layout;

    /// A readable id: the number in the first four bytes.
    pub(crate) fn oid(n: u32) -> ObjectId {
        let mut bytes = [0u8; 20];
        bytes[..4].copy_from_slice(&n.to_be_bytes());
        ObjectId::from_bytes(bytes)
    }

    /// One row as text: a character per lane, then the lines that touch the node.
    ///
    /// Lane characters: `*` the node (`M` for a merge), `|` a straight pass-through line, a space
    /// otherwise. Then, in edge order: `^a` a line entering from lane `a` above into the node,
    /// `vb` a line leaving the node down into lane `b`, `a>b` a pass-through line moving from
    /// lane `a` to lane `b`.
    pub(crate) fn render(row: &GraphRow<'_>) -> String {
        let width = row.width() as usize;
        let mut lanes = vec![' '; width];
        for e in row.edges {
            if e.kind == EdgeKind::Through && e.is_straight() {
                lanes[e.from_lane as usize] = '|';
            }
        }
        lanes[row.node_lane as usize] = if row.is_merge { 'M' } else { '*' };
        let mut text: String = lanes.into_iter().collect();
        let trimmed = text.trim_end().len();
        text.truncate(trimmed);
        for e in row.edges {
            match e.kind {
                EdgeKind::ToNode => text.push_str(&format!(" ^{}", e.from_lane)),
                EdgeKind::FromNode => text.push_str(&format!(" v{}", e.to_lane)),
                EdgeKind::Through if !e.is_straight() => {
                    text.push_str(&format!(" {}>{}", e.from_lane, e.to_lane))
                }
                EdgeKind::Through => {}
            }
        }
        text
    }

    /// Lays out `(id, parents)` in order and renders every row; also checks the contract.
    pub(crate) fn lay_out(commits: &[(u32, &[u32])]) -> Vec<String> {
        lay_out_with(LaneLayout::new(), commits)
    }

    pub(crate) fn lay_out_with(mut layout: LaneLayout, commits: &[(u32, &[u32])]) -> Vec<String> {
        for (row, (id, parents)) in commits.iter().enumerate() {
            let parents: Vec<ObjectId> = parents.iter().map(|&p| oid(p)).collect();
            assert_eq!(layout.push_commit(oid(*id), &parents), row as RowIndex);
        }
        assert_eq!(layout.row_count(), commits.len() as RowIndex);
        check_layout(&mut layout).expect("the rows keep the contract");
        let mut window = RowWindow::new();
        layout.fill_window(0..layout.row_count(), &mut window);
        window.iter().map(|row| render(&row)).collect()
    }

    #[test]
    fn an_empty_layout_has_no_rows() {
        let mut layout = LaneLayout::new();
        assert_eq!((layout.row_count(), layout.max_width()), (0, 0));
        let mut window = RowWindow::new();
        window.push_row(0, 0, false, &[]);
        layout.fill_window(0..10, &mut window);
        assert!(window.is_empty());
    }

    #[test]
    fn a_linear_history_stays_in_lane_zero() {
        assert_eq!(
            lay_out(&[(3, &[2]), (2, &[1]), (1, &[])]),
            ["* v0", "* ^0 v0", "* ^0"]
        );
    }

    #[test]
    fn two_unrelated_histories_have_two_roots() {
        assert_eq!(
            lay_out(&[(11, &[10]), (21, &[20]), (10, &[]), (20, &[])]),
            ["* v0", "|* v1", "*| ^0", " * ^1"]
        );
    }

    #[test]
    fn a_parent_that_never_arrives_leaves_its_line_open_to_the_last_row() {
        // 1's parent 0 is not in the history (a shallow clone).
        assert_eq!(
            lay_out(&[(2, &[1]), (1, &[0]), (9, &[])]),
            ["* v0", "* ^0 v0", "|*"]
        );
        let mut layout = LaneLayout::new();
        layout.push_commit(oid(1), &[oid(0)]);
        let mut window = RowWindow::new();
        layout.fill_window(0..1, &mut window);
        let row = window.get(0).unwrap();
        assert_eq!(render(&row), "* v0");
    }

    #[test]
    fn the_width_is_the_widest_row_so_far() {
        let mut layout = LaneLayout::new();
        layout.push_commit(oid(11), &[oid(10)]);
        assert_eq!(layout.max_width(), 1);
        layout.push_commit(oid(21), &[oid(20)]);
        assert_eq!(layout.max_width(), 2);
        layout.push_commit(oid(10), &[]);
        layout.push_commit(oid(20), &[]);
        layout.push_commit(oid(30), &[]);
        assert_eq!(layout.max_width(), 2);
    }

    #[test]
    fn a_window_is_clamped_to_the_rows_laid_out() {
        let mut layout = LaneLayout::new();
        for n in (1..=5).rev() {
            layout.push_commit(oid(n), &[oid(n - 1)]);
        }
        let mut window = RowWindow::new();
        layout.fill_window(3..100, &mut window);
        assert_eq!(window.len(), 2);
        layout.fill_window(5..9, &mut window);
        assert!(window.is_empty());
        layout.fill_window(Range { start: 4, end: 2 }, &mut window);
        assert!(window.is_empty());
        layout.fill_window(1..4, &mut window);
        let rendered: Vec<String> = window.iter().map(|r| render(&r)).collect();
        assert_eq!(rendered, ["* ^0 v0"; 3]);
    }

    #[test]
    fn a_branch_and_its_merge() {
        // 5 merges feature 3 into main 4; both forked from 1.
        assert_eq!(
            lay_out(&[(5, &[4, 3]), (3, &[2]), (4, &[1]), (2, &[1]), (1, &[])]),
            ["M v0 v1", "|* ^1 v1", "*| ^0 v0", "|* ^1 v1", "* ^0 ^1"]
        );
    }

    #[test]
    fn two_branches_interleaved_by_date_keep_their_lanes() {
        assert_eq!(
            lay_out(&[
                (13, &[12]),
                (22, &[21]),
                (12, &[11]),
                (21, &[11]),
                (11, &[10]),
                (10, &[]),
            ]),
            [
                "* v0",
                "|* v1",
                "*| ^0 v0",
                "|* ^1 v1",
                "* ^0 ^1 v0",
                "* ^0"
            ]
        );
    }

    #[test]
    fn a_lane_freed_by_an_ended_branch_is_reused() {
        assert_eq!(
            lay_out(&[(30, &[10]), (31, &[10]), (10, &[9]), (32, &[9]), (9, &[])]),
            ["* v0", "|* v1", "* ^0 ^1 v0", "|* v1", "* ^0 ^1"]
        );
    }

    #[test]
    fn a_lane_freed_at_a_node_is_not_reused_by_a_line_leaving_that_node() {
        assert_eq!(
            lay_out(&[(30, &[10]), (31, &[10]), (10, &[9, 8]), (8, &[9]), (9, &[])]),
            ["* v0", "|* v1", "M ^0 ^1 v0 v2", "| * ^2 v2", "* ^0 ^2"]
        );
    }

    #[test]
    fn an_octopus_merge_opens_one_lane_per_extra_parent() {
        assert_eq!(
            lay_out(&[
                (50, &[40, 41, 42, 43]),
                (41, &[40]),
                (42, &[40]),
                (43, &[40]),
                (40, &[]),
            ]),
            [
                "M v0 v1 v2 v3",
                "|*|| ^1 v1",
                "||*| ^2 v2",
                "|||* ^3 v3",
                "* ^0 ^1 ^2 ^3"
            ]
        );
    }

    #[test]
    fn a_merge_line_joins_a_lane_already_waiting_for_that_parent() {
        assert_eq!(
            lay_out(&[(60, &[51]), (61, &[52, 51]), (51, &[52]), (52, &[])]),
            ["* v0", "|M v1 v0", "*| ^0 v0", "* ^0 ^1"]
        );
    }

    #[test]
    fn the_node_takes_the_lane_of_its_own_branch_rather_than_a_merge_line() {
        // 61 is reached by 70's merge line (lane 1) and by its own branch tip 62 (lane 2).
        assert_eq!(
            lay_out(&[(70, &[60, 61]), (62, &[61]), (61, &[60]), (60, &[])]),
            ["M v0 v1", "||* v2", "| * ^2 ^1 v2", "* ^0 ^2"]
        );
    }

    #[test]
    fn a_merge_line_opens_in_the_free_lane_it_crosses_fewest_lines_to_reach() {
        let rows = lay_out(&[
            (100, &[90]),
            (101, &[91]),
            (102, &[92]),
            (103, &[93]),
            (104, &[94]),
            (91, &[]),
            // From lane 4: the hole in lane 1 is two lines away, a new lane 5 none.
            (94, &[97, 98]),
            // From lane 3: lane 1 is one line away, the first free lane on the right (6) two.
            (93, &[95, 96]),
        ]);
        assert_eq!(rows[5], "|*||| ^1");
        assert_eq!(rows[6], "| ||M ^4 v4 v5");
        assert_eq!(rows[7], "| |M|| ^3 v3 v1");
        // On equal distance the line goes left: the holes in lanes 1 and 3 are both next to 2.
        let rows = lay_out(&[
            (100, &[90]),
            (101, &[91]),
            (102, &[92]),
            (103, &[93]),
            (104, &[94]),
            (91, &[]),
            (93, &[]),
            (92, &[95, 96]),
        ]);
        assert_eq!(rows[7], "| M | ^2 v2 v1");
    }

    #[test]
    fn a_repeated_parent_is_a_second_line() {
        assert_eq!(lay_out(&[(10, &[9, 9]), (9, &[])]), ["M v0 v1", "* ^0 ^1"]);
    }

    #[test]
    fn a_commit_that_names_itself_as_a_parent_opens_a_line_to_a_later_copy() {
        assert_eq!(
            lay_out(&[(5, &[5]), (5, &[4]), (4, &[])]),
            ["* v0", "* ^0 v0", "* ^0"]
        );
        assert_eq!(
            lay_out(&[(7, &[6, 7]), (7, &[6]), (6, &[])]),
            ["M v0 v1", "|* ^1 v1", "* ^0 ^1"]
        );
    }

    #[test]
    fn a_parent_that_arrived_before_its_child_is_a_line_left_open() {
        assert_eq!(lay_out(&[(9, &[]), (10, &[9])]), ["*", "* v0"]);
    }

    #[test]
    fn a_duplicated_commit_is_a_new_branch_tip() {
        assert_eq!(
            lay_out(&[(20, &[19]), (20, &[19]), (19, &[])]),
            ["* v0", "|* v1", "* ^0 ^1"]
        );
    }

    #[test]
    fn lines_past_the_highest_lane_fold_into_it() {
        let mut commits: Vec<(u32, Vec<u32>)> = (0..6).map(|i| (100 + i, vec![90 + i])).collect();
        commits.push((80, vec![90, 91, 92, 93, 94, 95, 96]));
        commits.extend((0..7).rev().map(|i| (90 + i, vec![])));
        let commits: Vec<(u32, &[u32])> = commits.iter().map(|(c, p)| (*c, &p[..])).collect();
        let layout = LaneLayout::new().with_max_lane(2);
        let rows = lay_out_with(layout, &commits);
        assert_eq!(&rows[..4], ["* v0", "|* v1", "||* v2", "||* v2"]);
        let mut layout = LaneLayout::new().with_max_lane(2);
        for (id, parents) in &commits {
            let parents: Vec<ObjectId> = parents.iter().map(|&p| oid(p)).collect();
            layout.push_commit(oid(*id), &parents);
        }
        assert_eq!(layout.max_width(), 3);
        let mut window = RowWindow::new();
        layout.fill_window(0..layout.row_count(), &mut window);
        for row in window.iter() {
            assert!(row.node_lane <= 2);
            for e in row.edges {
                assert!(e.from_lane <= 2 && e.to_lane <= 2, "{e:?}");
            }
        }
    }

    /// Lays out the commits and returns the filled window.
    fn window_of(commits: &[(u32, &[u32])]) -> RowWindow {
        let mut layout = LaneLayout::new();
        for (id, parents) in commits {
            let parents: Vec<ObjectId> = parents.iter().map(|&p| oid(p)).collect();
            layout.push_commit(oid(*id), &parents);
        }
        let mut window = RowWindow::new();
        layout.fill_window(0..layout.row_count(), &mut window);
        window
    }

    /// The colour of every edge in `lane` (either end) and of nodes in it, over all rows.
    fn colors_in_lane(window: &RowWindow, lane: u16) -> Vec<ColorIndex> {
        let mut colors = Vec::new();
        for row in window.iter() {
            if row.node_lane == lane {
                colors.push(row.node_color);
            }
            for e in row.edges {
                let ends_here = match e.kind {
                    EdgeKind::FromNode => e.to_lane == lane,
                    _ => e.from_lane == lane,
                };
                if ends_here {
                    colors.push(e.color);
                }
            }
        }
        colors.sort_unstable();
        colors.dedup();
        colors
    }

    #[test]
    fn a_branch_keeps_one_colour_and_differs_from_its_neighbour() {
        let w = window_of(&[(5, &[4, 3]), (3, &[2]), (4, &[1]), (2, &[1]), (1, &[])]);
        let main = colors_in_lane(&w, 0);
        let feature = colors_in_lane(&w, 1);
        assert_eq!(main.len(), 1, "{main:?}");
        assert_eq!(feature.len(), 1, "{feature:?}");
        assert_ne!(main, feature);
    }

    #[test]
    fn side_by_side_tips_get_different_colours_from_their_neighbours() {
        let tips: Vec<(u32, Vec<u32>)> = (0..20).map(|i| (100 + i, vec![i])).collect();
        let tips: Vec<(u32, &[u32])> = tips.iter().map(|(c, p)| (*c, &p[..])).collect();
        let w = window_of(&tips);
        let last = w.get(19).unwrap();
        let mut by_lane = vec![None; 20];
        for e in last.edges {
            by_lane[e.from_lane as usize] = Some(e.color);
        }
        by_lane[last.node_lane as usize] = Some(last.node_color);
        let colors: Vec<ColorIndex> = by_lane.into_iter().map(Option::unwrap).collect();
        for pair in colors.windows(2) {
            assert_ne!(pair[0], pair[1], "{colors:?}");
        }
        assert!(colors.iter().all(|&c| c < LANE_COLORS), "{colors:?}");
    }

    #[test]
    fn a_reused_lane_gets_a_new_colour() {
        let w = window_of(&[(30, &[10]), (31, &[10]), (10, &[9]), (32, &[9]), (9, &[])]);
        let ended = w.get(1).unwrap().node_color;
        let reused = w.get(3).unwrap();
        assert_eq!(reused.node_lane, 1);
        assert_ne!(reused.node_color, ended);
        assert_ne!(reused.node_color, w.get(2).unwrap().node_color);
    }

    #[test]
    fn a_merge_line_in_a_new_lane_differs_from_its_node() {
        let w = window_of(&[
            (50, &[40, 41, 42, 43]),
            (41, &[40]),
            (42, &[40]),
            (43, &[40]),
            (40, &[]),
        ]);
        let merge = w.get(0).unwrap();
        let mut colors: Vec<ColorIndex> = merge.edges.iter().map(|e| e.color).collect();
        assert_eq!(colors[0], merge.node_color);
        colors.sort_unstable();
        colors.dedup();
        assert_eq!(colors.len(), 4, "{colors:?}");
    }

    /// A random history of `n` commits, children before parents: commit `k` (shown in
    /// descending order) has one to three parents among the few hundred commits below it, now
    /// and then a parent that never arrives, and roots.
    pub(crate) fn random_history(seed: u64, n: u32) -> Vec<(ObjectId, Vec<ObjectId>)> {
        let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut next = move |bound: u32| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % u64::from(bound)) as u32
        };
        (1..=n)
            .rev()
            .map(|k| {
                let count = match next(20) {
                    0 => 0,
                    1..=3 => 2,
                    4 => 3,
                    _ => 1,
                };
                let parents = (0..count)
                    .map(|_| oid(k.saturating_sub(1 + next(300))))
                    .collect();
                (oid(k), parents)
            })
            .collect()
    }

    type OwnedRow = (u16, ColorIndex, bool, Vec<Edge>);

    fn owned(window: &RowWindow) -> Vec<OwnedRow> {
        window
            .iter()
            .map(|r| (r.node_lane, r.node_color, r.is_merge, r.edges.to_vec()))
            .collect()
    }

    fn pushed(layout: LaneLayout, history: &[(ObjectId, Vec<ObjectId>)]) -> LaneLayout {
        let mut layout = layout;
        for (id, parents) in history {
            layout.push_commit(*id, parents);
        }
        layout
    }

    #[test]
    fn a_window_anywhere_equals_the_rows_laid_out_from_the_start() {
        let history = random_history(7, 3000);
        let mut layout = pushed(LaneLayout::new().with_checkpoint_interval(64), &history);
        let mut window = RowWindow::new();
        layout.fill_window(0..3000, &mut window);
        let all = owned(&window);
        assert!(layout.max_width() > 5, "the history is wide enough to test");
        // Forward, backward, across checkpoint boundaries, single rows, the last rows.
        let ranges = [
            2000..2060,
            63..65,
            64..128,
            1990..2000,
            0..1,
            2999..3000,
            127..129,
            500..1700,
            129..130,
            2940..3100,
        ];
        for range in ranges {
            layout.fill_window(range.clone(), &mut window);
            let end = range.end.min(3000) as usize;
            assert_eq!(owned(&window), all[range.start as usize..end], "{range:?}");
        }
    }

    #[test]
    fn rows_never_change_as_more_commits_arrive() {
        let history = random_history(11, 2000);
        let mut layout = LaneLayout::new().with_checkpoint_interval(32);
        let mut window = RowWindow::new();
        let mut seen: Vec<OwnedRow> = Vec::new();
        for chunk in history.chunks(137) {
            for (id, parents) in chunk {
                layout.push_commit(*id, parents);
            }
            layout.fill_window(0..layout.row_count(), &mut window);
            let now = owned(&window);
            assert_eq!(now[..seen.len()], seen[..]);
            seen = now;
        }
        let complete = pushed(LaneLayout::new(), &history);
        assert_eq!(complete.max_width(), layout.max_width());
    }

    #[test]
    fn a_window_replays_at_most_one_checkpoint_interval_before_its_rows() {
        let history = random_history(3, 10_000);
        let mut layout = pushed(LaneLayout::new().with_checkpoint_interval(64), &history);
        let mut window = RowWindow::new();
        for start in [9000, 100, 7777, 64, 5000] {
            let before = layout.replayed;
            layout.fill_window(start..start + 60, &mut window);
            let replayed = layout.replayed - before;
            assert!(replayed <= 64 + 60, "{replayed} rows replayed for {start}");
        }
        // Scrolling on from the last window replays only the new rows.
        layout.fill_window(5000..5060, &mut window);
        let before = layout.replayed;
        layout.fill_window(5060..5120, &mut window);
        assert_eq!(layout.replayed - before, 60);
    }

    #[test]
    fn the_layout_reports_its_heap_bytes() {
        assert_eq!(LaneLayout::new().memory().persistent, 0);
        let history = random_history(5, 20_000);
        let layout = pushed(LaneLayout::new().with_checkpoint_interval(256), &history);
        let memory = layout.memory();
        assert_eq!(memory.encoded_rows, layout.stream.len());
        assert_eq!(
            memory.checkpoints,
            layout.checkpoints.capacity() * std::mem::size_of::<Checkpoint>()
                + layout.checkpoint_colors.capacity()
        );
        assert_eq!(
            memory.persistent,
            layout.stream.capacity() + memory.checkpoints
        );
        assert!(memory.working > 0);
        // A few bytes per row, not a copy of the parents (20 bytes or more each).
        assert!(memory.encoded_rows < 20_000 * 6, "{memory:?}");
    }

    #[test]
    fn thousands_of_open_lines_fold_and_still_join_up() {
        // 3,000 branch tips whose parents arrive only at the end, oldest first.
        let mut history: Vec<(ObjectId, Vec<ObjectId>)> = (0..3000)
            .map(|i| (oid(100_000 + i), vec![oid(i)]))
            .collect();
        history.extend((0..3000).rev().map(|i| (oid(i), vec![])));
        for max_lane in [MAX_LANE, 1000] {
            let mut layout = pushed(LaneLayout::new().with_max_lane(max_lane), &history);
            assert_eq!(
                layout.max_width(),
                3000.min(u32::from(max_lane) + 1),
                "{max_lane}"
            );
            check_layout(&mut layout).expect("the rows keep the contract");
            let mut window = RowWindow::new();
            layout.fill_window(2990..3010, &mut window);
            assert!(window
                .iter()
                .all(|row| row.edges.iter().all(|e| e.to_lane <= max_lane)));
        }
    }

    #[test]
    fn options_are_ignored_once_rows_exist() {
        let history = random_history(9, 1000);
        let mut layout = pushed(LaneLayout::new(), &history[..500]);
        layout = layout.with_checkpoint_interval(7).with_max_lane(1);
        for (id, parents) in &history[500..] {
            layout.push_commit(*id, parents);
        }
        let mut window = RowWindow::new();
        layout.fill_window(0..1000, &mut window);
        let mut reference = pushed(LaneLayout::new(), &history);
        let mut expected = RowWindow::new();
        reference.fill_window(0..1000, &mut expected);
        assert_eq!(owned(&window), owned(&expected));
        layout.fill_window(900..960, &mut window);
        reference.fill_window(900..960, &mut expected);
        assert_eq!(owned(&window), owned(&expected));
    }

    /// The widest row among `rows` of a laid out history, found the slow way.
    fn widest(layout: &mut LaneLayout, rows: std::ops::Range<RowIndex>) -> u32 {
        let mut window = RowWindow::new();
        layout.fill_window(rows, &mut window);
        window.max_width()
    }

    #[test]
    fn the_width_through_a_row_is_exact() {
        // Rows 0 to 10: one branch (width 1). Then three tips, one more lane each (width 3).
        let mut commits: Vec<(u32, Vec<u32>)> = (0..10).map(|k| (k, vec![k + 1])).collect();
        commits.push((10, vec![]));
        commits.extend([(20, vec![30]), (21, vec![30]), (22, vec![30]), (30, vec![])]);
        let mut layout = LaneLayout::new().with_checkpoint_interval(4);
        for (id, parents) in &commits {
            let parents: Vec<ObjectId> = parents.iter().map(|&p| oid(p)).collect();
            layout.push_commit(oid(*id), &parents);
        }
        let rows = layout.row_count();
        assert_eq!(layout.max_width(), 3);
        for row in 0..rows {
            let slow = widest(&mut layout, 0..row + 1);
            assert_eq!(layout.max_width_through(row), slow, "row {row}");
        }
        assert_eq!(layout.max_width_through(2), 1);
        assert_eq!(layout.max_width_through(10), 1);
        assert_eq!(layout.max_width_through(rows - 1), 3);
        assert_eq!(
            layout.max_width_through(rows + 50),
            3,
            "past the end is the last row"
        );
        assert_eq!(LaneLayout::new().max_width_through(5), 0);
    }
}
