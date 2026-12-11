use super::*;
use crate::blame::CommitInfo;
use crate::blame::{BlameBatch, IncrementalParser};

fn hex(n: u32) -> String {
    format!("{n:040x}")
}

fn id(n: u32) -> ObjectId {
    ObjectId::from_hex(&hex(n)).unwrap()
}

/// Output text for one entry of commit `n` (lines counted from 1, as Git prints them). With
/// `first` the commit's metadata comes with it. Commit 0 is the all-zero id.
fn entry(n: u32, source: u32, result: u32, count: u32, file: &str, first: bool) -> String {
    let meta = if first {
        format!(
            "author Author {}\nauthor-mail <a{}@x.org>\nauthor-time {}\nauthor-tz +0100\n\
             summary commit {n}\n",
            n % 7,
            n % 7,
            1_700_000_000 + i64::from(n)
        )
    } else {
        String::new()
    };
    format!(
        "{} {source} {result} {count}\n{meta}filename {file}\n",
        hex(n)
    )
}

/// A parser and a model that follow each other, as a run's reader and the view do.
struct Pair {
    parser: IncrementalParser,
    model: BlameModel,
}

impl Pair {
    fn new(lines: u32) -> Pair {
        Pair {
            parser: IncrementalParser::new(),
            model: BlameModel::new(lines),
        }
    }

    fn apply(&mut self, text: &str) -> Result<()> {
        let mut batch = BlameBatch::default();
        self.parser.feed(text.as_bytes(), &mut batch)?;
        self.model.apply(batch)
    }
}

#[test]
fn lines_are_attributed_whatever_the_order_they_arrive_in() {
    let mut p = Pair::new(6);
    assert_eq!(p.model.attributed_lines(), 0);
    assert!(p.model.line(3).is_none());
    // Newest commit first, in the middle of the file; then the older ones around it.
    p.apply(&entry(3, 10, 3, 2, "new.txt", true)).unwrap();
    assert_eq!(p.model.attributed_lines(), 2);
    assert!(p.model.line(0).is_none() && p.model.line(1).is_none());
    p.apply(&(entry(1, 1, 1, 2, "old.txt", true) + &entry(1, 5, 5, 2, "old.txt", false)))
        .unwrap();
    assert_eq!(p.model.attributed_lines(), 6);
    assert!(p.model.is_complete());

    let line = p.model.line(3).unwrap();
    assert_eq!(line.attribution, Attribution::Commit(0));
    assert_eq!(line.file, b"new.txt");
    assert_eq!(line.source_line, 10, "line 2 of the entry that starts at 9");
    let commit = line.commit.unwrap();
    assert_eq!(commit.id, id(3));
    assert_eq!(commit.author, "Author 3");
    assert_eq!(commit.mail, "a3@x.org");
    assert_eq!(commit.summary, "commit 3");
    assert_eq!(commit.time, 1_700_000_003);
    assert_eq!(commit.tz_minutes, 60);
    assert_eq!(p.model.line(5).unwrap().source_line, 5);
    assert_eq!(p.model.line(0).unwrap().commit.unwrap().id, id(1));
    assert!(p.model.line(6).is_none(), "past the end");
    assert_eq!(p.model.commit_count(), 2);
}

#[test]
fn the_previous_version_and_the_name_in_that_commit_come_with_the_line() {
    let mut p = Pair::new(2);
    let text = format!(
        "{} 1 1 1\nauthor A\nsummary s\nprevious {} before.txt\nfilename after.txt\n\
         {} 1 2 1\nfilename before.txt\n",
        hex(2),
        hex(1),
        hex(1)
    );
    p.apply(&text).unwrap();
    let renamed = p.model.line(0).unwrap();
    assert_eq!(renamed.file, b"after.txt");
    let previous = renamed.previous.unwrap();
    assert_eq!(previous.commit, id(1));
    assert_eq!(previous.file, b"before.txt");
    assert_eq!(p.model.line(1).unwrap().previous, None);
}

#[test]
fn entries_of_one_commit_side_by_side_are_one_gutter_run() {
    let mut p = Pair::new(8);
    // Commit 1 twice side by side (the second from another place of its file, and another name),
    // commit 2 after them, a line nothing has reached yet, and commit 1 again.
    p.apply(&entry(1, 1, 1, 2, "a.txt", true)).unwrap();
    p.apply(&entry(1, 9, 3, 1, "b.txt", false)).unwrap();
    p.apply(&entry(2, 1, 4, 2, "a.txt", true)).unwrap();
    p.apply(&entry(1, 20, 7, 2, "a.txt", false)).unwrap();
    let a = Attribution::Commit(0);
    for line in 0..3 {
        let run = p.model.gutter_run(line).unwrap();
        assert_eq!((run.lines, run.attribution), (0..3, a), "line {line}");
    }
    for line in 3..5 {
        assert_eq!(p.model.gutter_run(line).unwrap().lines, 3..5, "line {line}");
    }
    assert!(p.model.gutter_run(5).is_none(), "not attributed yet");
    assert_eq!(p.model.gutter_run(6).unwrap().lines, 6..8);
    assert!(p.model.gutter_run(8).is_none());
    // The line keeps what is its own: the name in the commit and the source line.
    assert_eq!(p.model.line(2).unwrap().file, b"b.txt");
    assert_eq!(p.model.line(2).unwrap().source_line, 8);
    // Filling the gap with commit 1 makes one run of the three.
    p.apply(&entry(1, 30, 6, 1, "a.txt", false)).unwrap();
    assert_eq!(
        p.model.gutter_run(5).unwrap().lines,
        5..8,
        "touches the run after it"
    );
    assert_eq!(p.model.gutter_run(0).unwrap().lines, 0..3);
}

#[test]
fn lines_not_committed_yet_are_their_own_kind_and_have_no_commit() {
    let mut p = Pair::new(4);
    p.apply(&entry(0, 1, 2, 2, "f.txt", true)).unwrap();
    p.apply(&entry(5, 1, 1, 1, "f.txt", true)).unwrap();
    p.apply(&entry(5, 4, 4, 1, "f.txt", false)).unwrap();
    assert_eq!(p.model.commit_count(), 1, "the zero id is not a commit");
    let line = p.model.line(1).unwrap();
    assert_eq!(line.attribution, Attribution::NotCommitted);
    assert!(line.commit.is_none());
    assert_eq!(line.file, b"f.txt");
    assert_eq!(p.model.gutter_run(1).unwrap().lines, 1..3);
    assert_eq!(
        p.model.gutter_run(2).unwrap().attribution,
        Attribution::NotCommitted
    );
    assert_eq!(p.model.gutter_run(0).unwrap().lines, 0..1);
    assert_eq!(p.model.attribution(3), Some(Attribution::Commit(0)));
}

#[test]
fn an_entry_past_the_end_of_the_file_is_refused() {
    for (result, count) in [(3, 2), (1, 5), (5, 1), (4, 1), (1, 4_294_967_294)] {
        let mut p = Pair::new(4);
        // (result is counted from 1 in the text; line 5 does not exist in a file of 4)
        let r = p.apply(&entry(1, 1, result, count, "f", true));
        let fits = result - 1 + count <= 4;
        assert_eq!(r.is_ok(), fits, "result {result}, count {count}");
        if !fits {
            assert_eq!(p.model.attributed_lines(), 0);
        }
    }
}

#[test]
fn overlapping_entries_are_refused() {
    let mut p = Pair::new(6);
    p.apply(&entry(1, 1, 2, 3, "f", true)).unwrap();
    for (result, count) in [(2, 1), (4, 1), (1, 2), (4, 2), (1, 6)] {
        let before = p.model.attributed_lines();
        assert!(
            p.apply(&entry(2, 1, result, count, "f", false)).is_err(),
            "{result}+{count} overlaps lines 2 to 4"
        );
        assert_eq!(p.model.attributed_lines(), before);
    }
    // Next to it is fine.
    p.apply(&entry(2, 1, 1, 1, "f", false)).unwrap();
    p.apply(&entry(2, 1, 5, 2, "f", false)).unwrap();
    assert!(p.model.is_complete());
}

#[test]
fn entries_before_the_bad_one_stay_applied() {
    let mut p = Pair::new(3);
    let text = entry(1, 1, 1, 1, "f", true) + &entry(1, 1, 9, 1, "f", false);
    assert!(p.apply(&text).is_err());
    assert_eq!(p.model.attributed_lines(), 1);
    assert!(!p.model.is_complete());
}

#[test]
fn a_batch_that_names_a_row_that_does_not_exist_is_refused() {
    use crate::blame::{Entry, Origin};
    let origin = |commit, file| Origin {
        attribution: Attribution::Commit(commit),
        file,
        previous: None,
    };
    let entry_of = |origin| Entry {
        origin,
        source_start: 0,
        result_start: 0,
        count: 1,
    };
    // An entry that names an origin that is not there.
    let mut model = BlameModel::new(2);
    let batch = BlameBatch {
        entries: vec![entry_of(0)],
        ..BlameBatch::default()
    };
    assert!(model.apply(batch).is_err());
    // An origin that names a commit or a file that is not there.
    for bad in [origin(0, 0), origin(3, 0)] {
        let mut model = BlameModel::new(2);
        let batch = BlameBatch {
            origins: vec![bad],
            files: vec![b"f".as_slice().into()],
            ..BlameBatch::default()
        };
        assert!(model.apply(batch).is_err(), "{bad:?}");
    }
    // A commit that names an author that is not there.
    let mut model = BlameModel::new(2);
    let batch = BlameBatch {
        commits: vec![CommitInfo {
            id: id(1),
            author: 0,
            time: 0,
            tz_minutes: 0,
            summary: "s".into(),
            boundary: false,
        }],
        ..BlameBatch::default()
    };
    assert!(model.apply(batch).is_err());
}

#[test]
fn an_empty_file_has_nothing_to_blame() {
    let mut p = Pair::new(0);
    assert!(p.model.is_complete());
    assert!(p.model.line(0).is_none());
    assert!(p.model.gutter_run(0).is_none());
    assert!(p.apply(&entry(1, 1, 1, 1, "f", true)).is_err());
}

#[test]
fn the_boundary_mark_and_a_cut_summary_are_kept() {
    let mut p = Pair::new(1);
    let text = format!(
        "{} 1 1 1\nauthor A\nsummary root\nboundary\nfilename f\n",
        hex(1)
    );
    p.apply(&text).unwrap();
    assert!(p.model.commit(0).unwrap().boundary);
    assert!(p.model.commit(1).is_none());
}

/// The size of the model for a file as big as the biggest of the reference repository: 13,462
/// lines and 2,815 commits. Entries of 1 to 8 lines (about 3,000 entries), 7 authors, 3 file
/// names, a summary of about 10 bytes: the figure is a measure of the tables, and the
/// summaries' real length is added by the report.
#[test]
fn the_model_of_a_big_file_is_small() {
    const LINES: u32 = 13_462;
    const COMMITS: u32 = 2_815;
    let mut p = Pair::new(LINES);
    let mut seen = std::collections::HashSet::new();
    let mut text = String::new();
    let (mut next_line, mut n) = (1, 0);
    while next_line <= LINES {
        let count = (n % 8 + 1).min(LINES + 1 - next_line);
        let commit = 1 + (n * 7919) % COMMITS;
        let file = ["src/a.rs", "src/b.rs", "src/c.rs"][(n % 3) as usize];
        text.push_str(&entry(
            commit,
            1,
            next_line,
            count,
            file,
            seen.insert(commit),
        ));
        next_line += count;
        n += 1;
    }
    p.apply(&text).unwrap();
    assert!(p.model.is_complete());
    let bytes = p.model.heap_bytes();
    println!(
        "model of {LINES} lines, {} commits, {} entries: {bytes} bytes ({:.1} per line)",
        p.model.commit_count(),
        p.model.entries.len(),
        bytes as f64 / f64::from(LINES)
    );
    assert!(bytes < 1024 * 1024, "{bytes} bytes");
}

#[test]
fn single_line_entries_of_one_commit_are_one_gutter_run_in_any_order() {
    // Every other line of the old file was deleted: Git prints one entry for each line, as the
    // source lines are not next to each other. 4,000 entries, one commit.
    let n = 4_000u32;
    let mut order: Vec<u32> = (0..n).collect();
    // A fixed shuffle: odd lines first, then the even ones from the end.
    order.sort_by_key(|&i| if i % 2 == 1 { i } else { 2 * n - i });
    let mut p = Pair::new(n);
    for (k, &i) in order.iter().enumerate() {
        p.apply(&entry(7, 1 + 2 * i, 1 + i, 1, "f.txt", k == 0))
            .unwrap();
    }
    assert!(p.model.is_complete());
    assert_eq!(p.model.gutter_run_count(), 1);
    for line in [0, 1, 1999, 3999] {
        assert_eq!(p.model.gutter_run(line).unwrap().lines, 0..n);
    }
    // The source lines are still told apart: the run is only the gutter's.
    assert_eq!(p.model.line(10).unwrap().source_line, 20);
}

#[test]
fn gutter_runs_split_where_the_attribution_changes() {
    let mut p = Pair::new(8);
    p.apply(&entry(1, 1, 1, 2, "f", true)).unwrap();
    p.apply(&entry(2, 1, 3, 1, "f", true)).unwrap();
    p.apply(&entry(1, 9, 7, 2, "f", false)).unwrap();
    p.apply(&entry(0, 1, 6, 1, "f", false)).unwrap();
    p.apply(&entry(1, 5, 4, 2, "f", false)).unwrap();
    // Lines 1-2: commit 1. Line 3: commit 2. Lines 4-5: commit 1. Line 6: not committed.
    // Lines 7-8: commit 1.
    let runs: Vec<_> = (0..8)
        .map(|l| p.model.gutter_run(l).unwrap().lines)
        .collect();
    assert_eq!(runs, [0..2, 0..2, 2..3, 3..5, 3..5, 5..6, 6..8, 6..8]);
    assert_eq!(p.model.gutter_run_count(), 5);
}
