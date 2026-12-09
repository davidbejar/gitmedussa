//! The documented drain loop, written against the public API only: a loader thread sends owned
//! batches over a channel; the model owns a store and a boxed layout, appends each batch, pushes
//! each new row's id and parents (borrowed from the store) into the layout, sets refs that may
//! come before or after their commits, and paints a window with no per-row copy.
use gitmedussa_core::*;
use std::ops::Range;
use std::sync::mpsc;

// ---- loader side: owned compact batch -------------------------------------------------------
struct Batch {
    ids: Vec<ObjectId>,
    parent_end: Vec<u32>, // end offset into `parents`
    parents: Vec<ObjectId>,
    subject_end: Vec<u32>,
    text: String,
}

fn make_batch(first: u32, n: u32) -> Batch {
    let mut b = Batch {
        ids: vec![],
        parent_end: vec![],
        parents: vec![],
        subject_end: vec![],
        text: String::new(),
    };
    for i in first..first + n {
        b.ids.push(oid(i));
        if i + 1 < 1000 {
            b.parents.push(oid(i + 1));
        }
        b.parent_end.push(b.parents.len() as u32);
        b.text.push_str(&format!("subject {i}"));
        b.subject_end.push(b.text.len() as u32);
    }
    b
}
fn oid(n: u32) -> ObjectId {
    let mut a = [0u8; 20];
    a[..4].copy_from_slice(&n.to_be_bytes());
    ObjectId::from_bytes(a)
}

// ---- store ----------------------------------------------------------------------------------
#[derive(Default)]
struct Store {
    batches: Vec<(u32, Batch)>, // first row, batch
    rows: u32,
    refs: Vec<GitRef>,
    // labels per row that has any: (row, labels)
    labelled: Vec<(u32, Vec<GitRef>)>,
}
impl Store {
    fn resolve(&mut self) {
        let mut out: Vec<(u32, Vec<GitRef>)> = vec![];
        for (first, b) in &self.batches {
            for (i, id) in b.ids.iter().enumerate() {
                let mut l: Vec<GitRef> = self
                    .refs
                    .iter()
                    .filter(|r| r.target == *id)
                    .cloned()
                    .collect();
                if !l.is_empty() {
                    l.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
                    out.push((first + i as u32, l));
                }
            }
        }
        self.labelled = out;
    }
}
impl CommitRows for Store {
    fn row_count(&self) -> RowIndex {
        self.rows
    }
    fn commit(&self, row: RowIndex) -> Option<CommitView<'_>> {
        let k = self
            .batches
            .partition_point(|(f, _)| *f <= row)
            .checked_sub(1)?;
        let (first, b) = &self.batches[k];
        let i = (row - first) as usize;
        if i >= b.ids.len() {
            return None;
        }
        let ps = if i == 0 { 0 } else { b.parent_end[i - 1] } as usize;
        let ss = if i == 0 { 0 } else { b.subject_end[i - 1] } as usize;
        Some(CommitView {
            id: b.ids[i],
            parents: &b.parents[ps..b.parent_end[i] as usize],
            author_name: "a",
            author_email: "a@b",
            author_time: 0,
            author_utc_offset_minutes: 0,
            subject: &b.text[ss..b.subject_end[i] as usize],
        })
    }
    fn labels(&self, row: RowIndex) -> &[GitRef] {
        self.labelled
            .binary_search_by_key(&row, |(r, _)| *r)
            .map_or(&[], |k| &self.labelled[k].1[..])
    }
}
impl CommitStore for Store {
    type Batch = Batch;
    fn append(&mut self, batch: Batch) -> Range<RowIndex> {
        let start = self.rows;
        self.rows += batch.ids.len() as u32;
        if !batch.ids.is_empty() {
            self.batches.push((start, batch));
        }
        self.resolve();
        start..self.rows
    }
    fn set_refs(&mut self, refs: Vec<GitRef>) {
        self.refs = refs;
        self.resolve();
    }
}

// ---- layout ---------------------------------------------------------------------------------
#[derive(Default)]
struct Layout {
    n: u32,
    pushed_parents: usize,
}
impl GraphLayout for Layout {
    fn push_commit(&mut self, _id: ObjectId, parents: &[ObjectId]) -> RowIndex {
        self.pushed_parents += parents.len();
        self.n += 1;
        self.n - 1
    }
    fn row_count(&self) -> RowIndex {
        self.n
    }
    fn max_width(&self) -> u32 {
        1
    }
    fn fill_window(&mut self, r: Range<RowIndex>, out: &mut RowWindow) {
        out.clear();
        for _ in r.start..r.end.min(self.n) {
            out.push_row(0, 0, false, &[Edge::through(0, 0, 0)]);
        }
    }
}

// ---- the model: generic over the store, layout boxed ------------------------------------------
struct Model<S: CommitStore> {
    store: S,
    layout: Box<dyn GraphLayout>,
    rx: mpsc::Receiver<LoadEvent<S::Batch>>,
    window: RowWindow,
    finished: Option<RowIndex>,
    failed: Option<Error>,
    notified: u32,
}
impl<S: CommitStore> Model<S> {
    fn drain(&mut self) {
        let mut any = false;
        while let Ok(ev) = self.rx.try_recv() {
            any = true;
            match ev {
                LoadEvent::Commits(b) => {
                    for row in self.store.append(b) {
                        let c = self.store.commit(row).unwrap();
                        assert_eq!(self.layout.push_commit(c.id, c.parents), row);
                    }
                }
                LoadEvent::Opened(_) => {}
                LoadEvent::RefsKnown(r) => self.store.set_refs(r),
                LoadEvent::StashesKnown(_) => {}
                LoadEvent::Finished { total, .. } => self.finished = Some(total),
                LoadEvent::Failed(e) => self.failed = Some(e),
            }
        }
        if any {
            self.notified += 1;
        }
    }
    /// A frame: read N..M, no allocation in core after warm-up.
    fn frame(&mut self, range: Range<RowIndex>) -> usize {
        self.layout.fill_window(range.clone(), &mut self.window);
        let mut bytes = 0;
        for (i, row) in range.clone().enumerate() {
            let c = self.store.commit(row).unwrap();
            let g = self.window.get(i).unwrap();
            bytes += c.subject.len() + g.edges.len() + self.store.labels(row).len();
        }
        bytes
    }
}

fn tag(name: &str, t: ObjectId) -> GitRef {
    GitRef {
        kind: RefKind::Tag,
        name: name.into(),
        target: t,
        is_checked_out: false,
    }
}

#[test]
fn composes() {
    let (tx, rx) = mpsc::channel::<LoadEvent<Batch>>();
    let mut m = Model {
        store: Store::default(),
        layout: Box::new(Layout::default()),
        rx,
        window: RowWindow::new(),
        finished: None,
        failed: None,
        notified: 0,
    };
    let h = std::thread::spawn(move || {
        tx.send(LoadEvent::RefsKnown(vec![
            tag("early", oid(5)),
            tag("late", oid(500)),
        ]))
        .unwrap(); // before commits
        tx.send(LoadEvent::Commits(make_batch(0, 50))).unwrap();
        tx.send(LoadEvent::Commits(make_batch(50, 450))).unwrap();
        tx.send(LoadEvent::Commits(make_batch(500, 500))).unwrap();
        tx.send(LoadEvent::RefsKnown(vec![
            tag("early", oid(5)),
            tag("late", oid(500)),
            tag("after", oid(999)),
        ]))
        .unwrap(); // after
        tx.send(LoadEvent::Finished {
            total: 1000,
            stashes_unresolved: false,
        })
        .unwrap();
    });
    h.join().unwrap();
    m.drain();
    assert_eq!(m.notified, 1);
    assert_eq!(m.finished, Some(1000));
    assert_eq!(m.store.row_count(), 1000);
    assert_eq!(m.layout.row_count(), 1000);
    assert_eq!(m.store.labels(5)[0].name, "early");
    assert_eq!(m.store.labels(500)[0].name, "late");
    assert_eq!(m.store.labels(999)[0].name, "after");
    assert!(m.frame(480..520) > 0);
    // empty batch is accepted by this impl
    assert_eq!(m.store.append(make_batch(0, 0)), 1000..1000);
}
