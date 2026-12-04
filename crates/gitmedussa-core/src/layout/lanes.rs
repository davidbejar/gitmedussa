//! [`LaneLayout`], the incremental lane layout. See the [module documentation](super).

use std::ops::Range;

use crate::commit::RowIndex;
use crate::graph::{GraphLayout, RowWindow};
use crate::oid::ObjectId;

/// The incremental lane layout of the commit graph. See the [module documentation](super) for
/// the lane rules and the memory and time figures.
#[derive(Debug, Default)]
pub struct LaneLayout {
    rows: RowIndex,
}

impl LaneLayout {
    /// An empty layout.
    pub fn new() -> LaneLayout {
        LaneLayout::default()
    }
}

impl GraphLayout for LaneLayout {
    fn push_commit(&mut self, _id: ObjectId, _parents: &[ObjectId]) -> RowIndex {
        self.rows += 1;
        self.rows - 1
    }

    fn row_count(&self) -> RowIndex {
        self.rows
    }

    fn max_width(&self) -> u32 {
        0
    }

    fn fill_window(&mut self, _range: Range<RowIndex>, out: &mut RowWindow) {
        out.clear();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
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
        layout.fill_window(4..2, &mut window);
        assert!(window.is_empty());
        layout.fill_window(1..4, &mut window);
        let rendered: Vec<String> = window.iter().map(|r| render(&r)).collect();
        assert_eq!(rendered, ["* ^0 v0"; 3]);
    }
}
