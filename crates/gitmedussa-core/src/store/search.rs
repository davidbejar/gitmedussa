//! Searching the commits of a [`CommitTable`]: see [`CommitSearch`].

use std::mem::size_of;
use std::time::{Duration, Instant};

use crate::commit::{CommitRows, RowIndex};
use crate::store::batch::{CommitBatch, NO_AUTHOR};
use crate::store::matchset::MatchSet;
use crate::store::needle::Needle;
use crate::store::table::CommitTable;
use crate::store::visible::{ShownRows, VisibleRows};

/// Rows [`CommitSearch::advance_within`] looks at between two looks at the clock.
const STEP_ROWS: usize = 512;

/// The most subject text one slice looks at, in bytes, unless a single subject is longer. This
/// bounds a slice when subjects are long, whatever row budget the caller gave.
const SLICE_BYTES: usize = 32 << 10;

/// What one call to [`CommitSearch::advance`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Advance {
    /// Rows looked at in this call.
    pub rows: u32,
    /// Authors tested in this call (each is tested once for the whole search).
    pub authors: u32,
    /// Matches found in this call.
    pub new_matches: u32,
}

impl Advance {
    fn add(&mut self, other: Advance) {
        self.rows += other.rows;
        self.authors += other.authors;
        self.new_matches += other.new_matches;
    }

    fn is_empty(&self) -> bool {
        self.rows == 0 && self.authors == 0
    }
}

/// A search over the commits of one [`CommitTable`], run in slices on the thread that owns the
/// table, so that drawing never waits for it.
///
/// # What matches
///
/// One query string. A commit matches when the query occurs, ignoring case, in its subject (the
/// first line of the message), in its author's name or in its author's email; or when the query
/// is 4 to 40 hex digits and the commit's id starts with it. The message body is not searched.
/// The query is trimmed, and cut at 256 characters. How case is folded, and its limits, are in
/// the rules of the private `Needle` type: one character at a time, no normalisation, no full
/// case folding, and a non-ASCII letter never matches an ASCII one.
///
/// # Driving it
///
/// The search holds no borrow of the table: every call that reads rows is given the rows, a
/// `&CommitTable` or the [`ShownRows`] of a graph that hides branches (hidden commits never match;
/// the rows of the results stay table rows).
/// The owner calls [`advance_within`](CommitSearch::advance_within) (or
/// [`advance`](CommitSearch::advance) with a row budget) once per frame while
/// [`is_caught_up`](CommitSearch::is_caught_up) is false, and asks for the results while painting.
///
/// ```
/// use std::time::Duration;
/// use gitmedussa_core::{CommitSearch, CommitTable};
///
/// let table = CommitTable::new();
/// let mut search = CommitSearch::new();
/// search.set_query("fix");                       // the search box changed
/// // Once per frame, before painting:
/// if !search.is_caught_up(&table) {
///     search.advance_within(&table, Duration::from_micros(500));
///     // ask for another frame while the search is not caught up
/// }
/// // Painting a visible row, and the count shown in the box:
/// let dimmed = search.is_active() && !search.is_match(7);
/// let shown = format!("{} matches", search.match_count());
/// // Enter and Shift+Enter, from the selected row:
/// let next = search.next_match(7);
/// let previous = search.prev_match(7);
/// # let _ = (dimmed, shown, next, previous);
/// ```
///
/// Rows are looked at in order, so a match keeps its number while more are found, and rows that
/// arrive later (more batches appended to the table) are searched without starting again. When
/// the table is replaced by a reload the search notices (each table has an identity) and starts
/// again with the same query; [`restart`](CommitSearch::restart) does the same on demand.
///
/// # Cost
///
/// The results are one bit a row plus one 4-byte count for every 512 rows: 13 KB at 100,000 rows
/// and 130 KB at 1,000,000, whatever the query matches. A per-author bit set adds one bit an
/// author. Nothing is allocated per commit and no copy of the table is made. Each author is
/// tested once, not once per row.
#[derive(Debug, Default)]
pub struct CommitSearch {
    needle: Option<Needle>,
    /// The identity of the rows the results are about (the table's and the index's, see
    /// [`ShownRows::identity`]); 0 before the first look.
    table: (u64, u64),
    /// Rows `0..scanned` are looked at.
    scanned: RowIndex,
    hits: MatchSet,
    authors: AuthorHits,
}

/// Which authors match, by author number, as far as they have been tested.
#[derive(Debug, Default)]
struct AuthorHits {
    /// Authors `0..tested` have been tested.
    tested: u32,
    matching: u32,
    bits: Vec<u64>,
}

impl AuthorHits {
    fn contains(&self, author: u32) -> bool {
        author != NO_AUTHOR
            && self
                .bits
                .get((author / 64) as usize)
                .is_some_and(|w| w >> (author % 64) & 1 == 1)
    }

    /// Tests authors up to number `upto`: at most `budget` of them, and only while `bytes` of
    /// author text are left to look at (each author tested takes its text and one byte off; one
    /// is always tested). Returns how many.
    fn test(
        &mut self,
        needle: &Needle,
        table: &CommitTable,
        upto: u32,
        budget: usize,
        bytes: &mut usize,
    ) -> u32 {
        let end = upto.min(
            self.tested
                .saturating_add(budget.try_into().unwrap_or(u32::MAX)),
        );
        let start = self.tested;
        let words = end.div_ceil(64) as usize;
        if self.bits.len() < words {
            self.bits.resize(words, 0);
        }
        let mut n = start;
        while n < end && (n == start || *bytes > 0) {
            let (name, email) = table.author(n);
            if needle.matches(name) || needle.matches(email) {
                if let Some(word) = self.bits.get_mut((n / 64) as usize) {
                    *word |= 1 << (n % 64);
                }
                self.matching += 1;
            }
            *bytes = bytes.saturating_sub(name.len() + email.len() + 1);
            n += 1;
        }
        self.tested = n;
        n - start
    }
}

impl CommitSearch {
    /// A search with no query.
    pub fn new() -> CommitSearch {
        CommitSearch::default()
    }

    /// Sets the query. Returns true when it changed: the results start again, and an empty query
    /// ends the search and frees what it held. The same query (after trimming) changes nothing.
    pub fn set_query(&mut self, query: &str) -> bool {
        let needle = Needle::new(query);
        if needle.as_ref().map(Needle::text) == self.needle.as_ref().map(Needle::text) {
            return false;
        }
        let active = needle.is_some();
        self.needle = needle;
        self.restart();
        if !active {
            self.hits.release();
            self.authors = AuthorHits::default();
        }
        true
    }

    /// The query as searched: trimmed, and cut when too long. Empty when there is no search.
    pub fn query(&self) -> &str {
        self.needle.as_ref().map_or("", Needle::text)
    }

    /// True when there is a query.
    pub fn is_active(&self) -> bool {
        self.needle.is_some()
    }

    /// Drops the results and starts again with the same query. The search notices a new table by
    /// itself; this is for a caller that wants to start again on the same table.
    pub fn restart(&mut self) {
        self.table = (0, 0);
        self.scanned = 0;
        self.hits.clear();
        self.authors.tested = 0;
        self.authors.matching = 0;
        self.authors.bits.clear();
    }

    /// Looks at up to `max_rows` more rows of `table`, and at the authors they need (each author
    /// tested counts as one row of the budget). A budget of 0 does nothing. A call is also kept
    /// to about 32 KB of subject and author text, unless one subject or author is longer: it is
    /// looked at whole.
    pub fn advance<'a>(&mut self, rows: impl Into<ShownRows<'a>>, max_rows: usize) -> Advance {
        let rows = rows.into();
        let table = rows.table();
        let shown = rows.visible();
        let mut done = Advance::default();
        let CommitSearch {
            needle: Some(needle),
            table: searched,
            scanned,
            hits,
            authors,
        } = self
        else {
            return done;
        };
        if *searched != rows.identity() {
            *searched = rows.identity();
            *scanned = 0;
            hits.clear();
            *authors = AuthorHits::default();
        }
        // One allocation for all the rows loaded so far, not one every time a slice passes a
        // power of two.
        hits.reserve_rows(table.row_count());
        let mut budget = max_rows;
        let mut bytes = SLICE_BYTES;
        let found_before = hits.len();
        while budget > 0 && bytes > 0 {
            let Some((batch, first)) = table.locate(*scanned) else {
                break;
            };
            let needed = batch.author_base + batch.author_starts.len() as u32;
            if authors.tested < needed {
                let tested = authors.test(needle, table, needed, budget, &mut bytes);
                done.authors += tested;
                budget = budget.saturating_sub(tested as usize);
                if authors.tested < needed {
                    break;
                }
            }
            let (rows, text) = slice_rows(batch, first, budget, bytes);
            if rows == 0 {
                break;
            }
            scan(
                needle,
                authors,
                hits,
                batch,
                first..first + rows,
                *scanned,
                shown,
            );
            *scanned += rows as RowIndex;
            done.rows += rows as u32;
            budget -= rows;
            bytes = bytes.saturating_sub(text);
        }
        done.new_matches = hits.len() - found_before;
        done
    }

    /// Looks at more rows until `budget` has passed or the search has caught up, in steps of
    /// [`advance`](CommitSearch::advance) with 512 rows. It always takes one step, so a zero
    /// budget still makes progress, and the clock is read between steps, so a call can last one
    /// step longer than `budget`.
    ///
    /// A step is bounded in work whatever the query and the text: at most 512 rows, authors
    /// included, and about 32 KB of subject and author text (a step is not cut inside one
    /// subject, which is at most a few KB, or inside one author, which is about 2 KB). Matching
    /// takes time linear in that text, never in the length of the query times the text. A step
    /// took 2 to 70 microseconds on ordinary history and at most about 1 ms on hostile text of
    /// the same size (see "Commit search" in `crates/README.md`).
    pub fn advance_within<'a>(
        &mut self,
        rows: impl Into<ShownRows<'a>>,
        budget: Duration,
    ) -> Advance {
        let table = rows.into();
        let started = Instant::now();
        let mut total = Advance::default();
        loop {
            let step = self.advance(table, STEP_ROWS);
            total.add(step);
            if step.is_empty() || self.is_caught_up(table) || started.elapsed() >= budget {
                return total;
            }
        }
    }

    /// True when every row of `table` has been looked at, or there is no query. Rows appended to
    /// the table later make it false again.
    pub fn is_caught_up<'a>(&self, rows: impl Into<ShownRows<'a>>) -> bool {
        let rows = rows.into();
        self.needle.is_none()
            || (self.table == rows.identity() && self.scanned >= rows.table().row_count())
    }

    /// The rows looked at so far: every row below this one is known to match or not.
    pub fn scanned_rows(&self) -> RowIndex {
        self.scanned
    }

    /// The matches so far.
    pub fn match_count(&self) -> u32 {
        self.hits.len()
    }

    /// True when `row` is a match. Constant time; false for a row not looked at yet.
    pub fn is_match(&self, row: RowIndex) -> bool {
        self.hits.contains(row)
    }

    /// The place of `row` among the matches, from 1 ("12 of 340"), when it is one.
    pub fn ordinal(&self, row: RowIndex) -> Option<u32> {
        self.hits.contains(row).then(|| self.hits.rank(row) + 1)
    }

    /// The `k`th match (from 0).
    pub fn nth_match(&self, k: u32) -> Option<RowIndex> {
        self.hits.select(k)
    }

    /// The first match after `row`, or the first one when there is none after it. `None` only
    /// when there is no match. It looks at no row: it uses the counts.
    pub fn next_match(&self, row: RowIndex) -> Option<RowIndex> {
        self.hits.next_wrapping(row)
    }

    /// The last match before `row`, or the last one when there is none before it.
    pub fn prev_match(&self, row: RowIndex) -> Option<RowIndex> {
        self.hits.prev_wrapping(row)
    }

    /// The heap bytes the search holds (allocated).
    pub fn heap_bytes(&self) -> usize {
        self.hits.heap_bytes()
            + self.authors.bits.capacity() * size_of::<u64>()
            + self.needle.as_ref().map_or(0, Needle::heap_bytes)
    }
}

/// How many rows of `batch` from `first` one slice takes, and how many bytes of subject text they
/// hold: at most `budget` rows, and at most the rows that start within `bytes` of subject text
/// (but one at least, however long its subject).
fn slice_rows(batch: &CommitBatch, first: usize, budget: usize, bytes: usize) -> (usize, usize) {
    let rows = batch.rows.get(first..).unwrap_or_default();
    let n = rows.len().min(budget);
    let Some(head) = rows.first() else {
        return (0, 0);
    };
    let limit = (head.subject_start as usize).saturating_add(bytes);
    let within = rows
        .get(..n)
        .unwrap_or_default()
        .partition_point(|r| (r.subject_start as usize) < limit);
    let taken = within.clamp(1, n.max(1)).min(n);
    let end = batch
        .rows
        .get(first + taken)
        .map_or(batch.subjects.len(), |r| r.subject_start as usize);
    (taken, end.saturating_sub(head.subject_start as usize))
}

/// Looks at rows `range` of `batch` (the first of them is row `base`) and records the matches.
fn scan(
    needle: &Needle,
    authors: &AuthorHits,
    hits: &mut MatchSet,
    batch: &CommitBatch,
    range: std::ops::Range<usize>,
    base: RowIndex,
    shown: Option<&VisibleRows>,
) {
    let count = range.len() as RowIndex;
    hits.reserve_rows(base + count);
    if needle.is_ascii() {
        scan_subjects_ascii(needle, hits, batch, range.clone(), base);
    } else {
        for (k, i) in range.clone().enumerate() {
            if needle.matches(batch.subject(i)) {
                hits.insert(base + k as RowIndex);
            }
        }
    }
    if authors.matching > 0 || needle.is_hash_query() {
        let ids = batch.ids.get(range.clone()).unwrap_or_default();
        let rows = batch.rows.get(range).unwrap_or_default();
        for (k, (row, id)) in rows.iter().zip(ids).enumerate() {
            let at = base + k as RowIndex;
            if !hits.contains(at) && (authors.contains(row.author) || needle.is_hash_prefix_of(id))
            {
                hits.insert(at);
            }
        }
    }
    if let Some(shown) = shown {
        // A hidden commit is no match: it is not in the graph.
        hits.mask(base, base + count, |word| shown.word(word));
    }
    hits.seal(base, base + count);
}

/// The subjects of rows `range`, as one stretch of the batch's text: find the query in it, and
/// map each hit back to its row. A hit that runs over the end of a subject is not a match.
fn scan_subjects_ascii(
    needle: &Needle,
    hits: &mut MatchSet,
    batch: &CommitBatch,
    range: std::ops::Range<usize>,
    base: RowIndex,
) {
    let Some(rows) = batch.rows.get(range.clone()) else {
        return;
    };
    let Some(head) = rows.first() else {
        return;
    };
    let text = batch.subjects.as_bytes();
    let end = batch
        .rows
        .get(range.end)
        .map_or(text.len(), |r| r.subject_start as usize);
    let Some(hay) = text.get(..end) else {
        return;
    };
    let len = needle.byte_len();
    let mut pos = head.subject_start as usize;
    let mut j = 0;
    // The comparisons that failed in row `spent_row`; past a few times its length the rest of
    // the row is searched by the linear search, so a row costs time in proportion to its length
    // however long the query is.
    let (mut spent_row, mut spent) = (usize::MAX, 0usize);
    while let Some(at) = needle.candidate(hay, pos) {
        while rows
            .get(j + 1)
            .is_some_and(|next| next.subject_start as usize <= at)
        {
            j += 1;
        }
        let Some(row) = rows.get(j) else {
            return;
        };
        let row_start = row.subject_start as usize;
        let row_end = rows
            .get(j + 1)
            .map_or(end, |next| next.subject_start as usize);
        // A needle that would run over into the next subject fits nowhere from here on in this
        // row: not a hit, and not worth comparing.
        let mut hit = false;
        if at + len <= row_end {
            if spent_row != j {
                (spent_row, spent) = (j, 0);
            }
            let (same, cost) = needle.verify(hay, at);
            if same {
                hit = true;
            } else {
                spent += cost;
                if spent <= Needle::allowance(row_end - row_start) {
                    pos = at + 1;
                    continue;
                }
                hit = hay
                    .get(at + 1..row_end)
                    .is_some_and(|rest| needle.search_ascii(rest).is_some());
            }
        }
        if hit {
            hits.insert(base + j as RowIndex);
        }
        pos = row_end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::{CommitRows, CommitStore, CommitView};
    use crate::oid::ObjectId;
    use crate::store::batch::CommitBatchBuilder;
    use crate::store::needle::Needle;
    use std::time::Instant;

    const NAMES: [(&str, &str); 5] = [
        ("Ada Lovelace", "ada@example.com"),
        ("Zoë Müller", "zoe.mueller@Example.org"),
        ("Иван Петров", "ivan@example.ru"),
        ("Grace Hopper", "grace@navy.example"),
        ("林 太郎", "taro@example.jp"),
    ];

    const SUBJECTS: [&str; 9] = [
        "Fix parser crash on empty input",
        "Add École de Paris theme",
        "Refactor graph layout",
        "",
        "Bump version to 1.2.3",
        "added cafe feed deadbeef notes",
        "Исправить ошибку разбора",
        "fix typo in README",
        "Merge branch 'feature/search'",
    ];

    fn oid(n: u32) -> ObjectId {
        let mut a = [0u8; 20];
        let mut x = u64::from(n).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        for chunk in a.chunks_mut(8) {
            x ^= x >> 29;
            x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x ^= x >> 32;
            let bytes = x.to_be_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
        ObjectId::from_bytes(a)
    }

    fn subject_of(n: u32) -> String {
        let base = SUBJECTS[(n.wrapping_mul(7) % 9) as usize];
        if n.is_multiple_of(5) {
            format!("{base} #{n}")
        } else {
            base.to_string()
        }
    }

    /// Appends commits `from..to` to `table` as one batch.
    fn grow(table: &mut CommitTable, builder: &mut CommitBatchBuilder, from: u32, to: u32) {
        for i in from..to {
            let (name, email) = NAMES[(i.wrapping_mul(3) % 5) as usize];
            let subject = subject_of(i);
            builder.push(CommitView {
                id: oid(i),
                parents: &[],
                author_name: name,
                author_email: email,
                author_time: 1_700_000_000,
                author_utc_offset_minutes: 0,
                subject: &subject,
            });
        }
        table.append(builder.take_batch());
    }

    /// A table of `rows` commits built from batches of the given sizes (repeating the last).
    fn table(rows: u32, sizes: &[u32]) -> CommitTable {
        let mut table = CommitTable::new();
        let mut builder = CommitBatchBuilder::new();
        let mut n = 0;
        let mut k = 0;
        while n < rows {
            let size = sizes[k.min(sizes.len() - 1)];
            k += 1;
            grow(&mut table, &mut builder, n, (n + size).min(rows));
            n = (n + size).min(rows);
        }
        table
    }

    /// The simple way: read each commit and compare lower-cased text.
    fn oracle(table: &CommitTable, query: &str) -> Vec<RowIndex> {
        let fold = |s: &str| -> String {
            s.chars()
                .map(|c| {
                    if c.is_ascii() {
                        c.to_ascii_lowercase()
                    } else {
                        let l: Vec<char> = c.to_lowercase().collect();
                        if l.len() == 1 && !l[0].is_ascii() {
                            l[0]
                        } else {
                            c
                        }
                    }
                })
                .collect()
        };
        let q = fold(query.trim());
        if q.is_empty() {
            return Vec::new();
        }
        let hex = (4..=40).contains(&q.len()) && q.bytes().all(|b| b.is_ascii_hexdigit());
        (0..table.row_count())
            .filter(|&r| {
                let c = table.commit(r).unwrap();
                fold(c.subject).contains(&q)
                    || fold(c.author_name).contains(&q)
                    || fold(c.author_email).contains(&q)
                    || (hex && c.id.to_hex().as_str().starts_with(&q))
            })
            .collect()
    }

    fn found(search: &CommitSearch) -> Vec<RowIndex> {
        (0..search.match_count())
            .map(|k| search.nth_match(k).unwrap())
            .collect()
    }

    fn run(search: &mut CommitSearch, table: &CommitTable, slice: usize) {
        let mut guard = 0;
        while !search.is_caught_up(table) {
            let step = search.advance(table, slice);
            assert!(step.rows + step.authors > 0, "no progress");
            guard += 1;
            assert!(guard < 1_000_000);
        }
    }

    const QUERIES: [&str; 20] = [
        "fix",
        "FIX",
        "e",
        "é",
        "école",
        "ÉCOLE de",
        "zoë",
        "müller",
        "мир",
        "исправить",
        "ИВАН",
        "ada@",
        "example.org",
        "taro",
        "dead",
        "added",
        "1.2.3",
        "#10",
        "branch 'f",
        "nothing",
    ];

    #[test]
    fn it_finds_what_the_simple_way_finds() {
        for sizes in [&[64][..], &[3, 17, 100][..], &[1000][..], &[1][..]] {
            let table = table(700, sizes);
            for slice in [1, 7, 100, 1 << 20] {
                for query in QUERIES {
                    let mut search = CommitSearch::new();
                    assert!(search.set_query(query));
                    run(&mut search, &table, slice);
                    assert_eq!(
                        found(&search),
                        oracle(&table, query),
                        "{query:?} batches {sizes:?} slice {slice}"
                    );
                    assert_eq!(search.scanned_rows(), table.row_count());
                }
            }
        }
    }

    #[test]
    fn every_field_counts_and_the_text_around_does_not() {
        let table = table(60, &[16]);
        let mut s = CommitSearch::new();
        s.set_query("crash on empty");
        run(&mut s, &table, 64);
        assert!(s.match_count() > 0);
        for r in 0..60 {
            assert_eq!(
                s.is_match(r),
                table.commit(r).unwrap().subject.contains("crash on empty")
            );
        }
        // An author's name and email, in any case.
        s.set_query("GRACE HOPPER");
        run(&mut s, &table, 64);
        assert!(s.is_match(1)); // row 1 has author number (1 * 3) % 5 = 3, Grace Hopper
        assert_eq!(found(&s), oracle(&table, "GRACE HOPPER"));
        s.set_query("NAVY.example");
        run(&mut s, &table, 64);
        assert_eq!(found(&s), oracle(&table, "navy.example"));
        assert!(s.match_count() > 0);
    }

    #[test]
    fn a_hit_never_runs_across_two_subjects() {
        let mut builder = CommitBatchBuilder::new();
        for (i, subject) in ["ab", "cd", "", "c", "bc"].iter().enumerate() {
            builder.push(CommitView {
                id: oid(i as u32),
                parents: &[],
                author_name: "n",
                author_email: "m",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject,
            });
        }
        let mut table = CommitTable::new();
        table.append(builder.take_batch());
        let mut s = CommitSearch::new();
        s.set_query("bc");
        run(&mut s, &table, 100);
        assert_eq!(found(&s), [4]);
        s.set_query("abcd");
        run(&mut s, &table, 100);
        assert_eq!(s.match_count(), 0);
    }

    /// Long repetitive subjects (mostly `a`) and long repetitive queries with a short tail, some
    /// subjects equal to the query: the scan of a row passes its allowance and hands over to the
    /// linear search, and still finds exactly what the simple way finds.
    #[test]
    fn repetitive_subjects_and_queries_hand_over_to_the_linear_search_correctly() {
        let mut seed = 0x6a09_e667_f3bc_c908u64;
        let mut next = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for round in 0..80u32 {
            let reps = 1 + next(120) as usize;
            let tail = ["b", "ab", "Ba", "", "bb"][next(5) as usize];
            let query = format!("{}{tail}", "a".repeat(reps));
            let mut table = CommitTable::new();
            let mut builder = CommitBatchBuilder::new();
            let mut n = 0;
            for _ in 0..1 + next(4) {
                for _ in 0..1 + next(60) {
                    let subject: String = match next(6) {
                        0 => query.to_uppercase(),
                        1 => String::new(),
                        _ => (0..next(700))
                            .map(|_| match next(50) {
                                0 => 'b',
                                1 => 'B',
                                _ => 'a',
                            })
                            .collect(),
                    };
                    builder.push(CommitView {
                        id: oid(round * 10_000 + n),
                        parents: &[],
                        author_name: "n",
                        author_email: "m",
                        author_time: 0,
                        author_utc_offset_minutes: 0,
                        subject: &subject,
                    });
                    n += 1;
                }
                table.append(builder.take_batch());
            }
            let mut s = CommitSearch::new();
            s.set_query(&query);
            run(&mut s, &table, 1 + next(600) as usize);
            assert_eq!(
                found(&s),
                oracle(&table, &query),
                "round {round}: {query:?}"
            );
        }
    }

    /// Short random subjects over a small alphabet (so that hits across two subjects would be
    /// common if the scan let them through), many empty, in batches of random sizes, searched in
    /// random slices while the table grows: always what the simple way finds.
    #[test]
    fn random_short_subjects_in_random_batches_and_slices() {
        let mut seed = 0x0123_4567_89ab_cdefu64;
        let mut next = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        const PIECES: [&str; 8] = ["a", "b", "c", "A", "é", "É", "ж", " "];
        const PEOPLE: [(&str, &str); 3] = [("Ab", "c@x"), ("Éa", "b@y"), ("", "")];
        for round in 0..60 {
            let mut table = CommitTable::new();
            let mut builder = CommitBatchBuilder::new();
            let mut subjects: Vec<String> = Vec::new();
            let query: String = (0..1 + next(3))
                .map(|_| PIECES[next(PIECES.len() as u64) as usize])
                .collect();
            if query.trim().is_empty() {
                continue;
            }
            let mut s = CommitSearch::new();
            s.set_query(&query);
            for _ in 0..1 + next(6) {
                let size = 1 + next(40) as u32;
                for i in 0..size {
                    let len = if next(4) == 0 { 0 } else { next(4) };
                    let subject: String = (0..len)
                        .map(|_| PIECES[next(PIECES.len() as u64) as usize])
                        .collect();
                    let (name, email) = PEOPLE[next(3) as usize];
                    builder.push(CommitView {
                        id: oid(round * 1000 + subjects.len() as u32 + i),
                        parents: &[],
                        author_name: name,
                        author_email: email,
                        author_time: 0,
                        author_utc_offset_minutes: 0,
                        subject: &subject,
                    });
                    subjects.push(subject);
                }
                table.append(builder.take_batch());
                // Part-way through, sometimes, before the next batch arrives.
                if next(2) == 0 {
                    s.advance(&table, 1 + next(30) as usize);
                }
            }
            while !s.is_caught_up(&table) {
                s.advance(&table, 1 + next(30) as usize);
            }
            assert_eq!(
                found(&s),
                oracle(&table, &query),
                "{query:?} in {subjects:?}"
            );
        }
    }

    #[test]
    fn a_word_that_is_also_hex_matches_the_text_and_the_hash() {
        let table = table(300, &[64]);
        // "dead" and "cafe" are subject words; some ids start with them only by luck, so build
        // the query from a real id too.
        let id = table.commit(123).unwrap().id.to_hex();
        let prefix = &id.as_str()[..6];
        for q in ["dead", "cafe", "added", prefix] {
            let mut s = CommitSearch::new();
            s.set_query(q);
            run(&mut s, &table, 50);
            assert_eq!(found(&s), oracle(&table, q), "{q}");
        }
        let mut s = CommitSearch::new();
        s.set_query(prefix);
        run(&mut s, &table, 50);
        assert!(s.is_match(123));
        // Fewer than four digits is not a hash.
        s.set_query(&id.as_str()[..3]);
        run(&mut s, &table, 50);
        assert_eq!(found(&s), oracle(&table, &id.as_str()[..3]));
    }

    #[test]
    fn rows_that_arrive_later_are_searched_without_starting_again() {
        let mut table = CommitTable::new();
        let mut builder = CommitBatchBuilder::new();
        let mut s = CommitSearch::new();
        s.set_query("fix");
        let mut rows = 0;
        for upto in [100u32, 250, 251, 500] {
            grow(&mut table, &mut builder, rows, upto);
            rows = upto;
            assert!(!s.is_caught_up(&table));
            let before = s.scanned_rows();
            s.advance(&table, 17);
            assert!(
                s.scanned_rows() > before,
                "{upto} rows: searched on, not again"
            );
            run(&mut s, &table, 33);
            assert!(s.is_caught_up(&table));
            assert_eq!(found(&s), oracle(&table, "fix"), "{upto} rows");
        }
        assert_eq!(s.scanned_rows(), 500);
    }

    #[test]
    fn the_same_query_keeps_the_results_and_another_one_starts_again() {
        let table = table(300, &[64]);
        let mut s = CommitSearch::new();
        assert!(s.set_query("fix"));
        run(&mut s, &table, 1000);
        let count = s.match_count();
        assert!(count > 0);
        assert!(!s.set_query("fix"));
        assert!(!s.set_query("  fix  "));
        assert_eq!(s.match_count(), count);
        assert_eq!(s.query(), "fix");
        assert!(s.set_query("typo"));
        assert_eq!((s.match_count(), s.scanned_rows()), (0, 0));
        assert!(!s.is_caught_up(&table));
        run(&mut s, &table, 1000);
        assert_eq!(found(&s), oracle(&table, "typo"));
    }

    #[test]
    fn an_empty_query_is_no_search_and_holds_nothing() {
        let table = table(300, &[64]);
        let mut s = CommitSearch::new();
        assert!(!s.is_active());
        assert!(s.is_caught_up(&table));
        assert_eq!(s.advance(&table, 100), Advance::default());
        s.set_query("fix");
        assert!(s.is_active());
        run(&mut s, &table, 1000);
        assert!(s.heap_bytes() > 0);
        assert!(s.set_query("   "));
        assert!(!s.is_active());
        assert_eq!(s.query(), "");
        assert_eq!(
            (s.match_count(), s.scanned_rows(), s.heap_bytes()),
            (0, 0, 0)
        );
        assert!(!s.is_match(0));
        assert!(s.is_caught_up(&table));
        assert_eq!(s.advance(&table, 100), Advance::default());
        assert_eq!(s.next_match(0), None);
    }

    #[test]
    fn a_new_table_starts_the_results_again() {
        let one = table(300, &[64]);
        let mut s = CommitSearch::new();
        s.set_query("fix");
        run(&mut s, &one, 1000);
        // A reload makes a new table; it is noticed even if it is as long as the old one.
        let two = table(300, &[50]);
        assert!(!s.is_caught_up(&two));
        run(&mut s, &two, 1000);
        assert_eq!(found(&s), oracle(&two, "fix"));
        s.restart();
        assert_eq!((s.match_count(), s.scanned_rows()), (0, 0));
        assert_eq!(s.query(), "fix");
        run(&mut s, &two, 1000);
        assert_eq!(found(&s), oracle(&two, "fix"));
    }

    #[test]
    fn a_new_query_part_way_through_starts_again_and_finds_everything() {
        let table = table(3000, &[700]);
        let mut s = CommitSearch::new();
        s.set_query("fix");
        s.advance(&table, 900);
        assert!(s.scanned_rows() > 0 && !s.is_caught_up(&table));
        assert!(s.set_query("ADA@"));
        assert_eq!((s.scanned_rows(), s.match_count()), (0, 0));
        run(&mut s, &table, 250);
        assert_eq!(found(&s), oracle(&table, "ada@"));
    }

    #[test]
    fn new_refs_leave_the_results_alone() {
        let mut table = table(1000, &[300]);
        let mut s = CommitSearch::new();
        s.set_query("typo");
        run(&mut s, &table, 1000);
        let before = found(&s);
        let head = table.commit(17).unwrap().id;
        table.set_refs(vec![crate::refs::GitRef {
            name: "main".into(),
            kind: crate::refs::RefKind::LocalBranch,
            target: head,
            is_checked_out: true,
        }]);
        assert!(s.is_caught_up(&table));
        assert_eq!(s.advance(&table, 100), Advance::default());
        assert_eq!(found(&s), before);
    }

    #[test]
    fn matches_are_numbered_and_stepped_through() {
        let table = table(400, &[64]);
        let mut s = CommitSearch::new();
        s.set_query("typo");
        run(&mut s, &table, 1000);
        let rows = oracle(&table, "typo");
        assert!(rows.len() > 3);
        for (k, &r) in rows.iter().enumerate() {
            assert_eq!(s.ordinal(r), Some(k as u32 + 1));
            assert_eq!(s.nth_match(k as u32), Some(r));
            let next = rows[(k + 1) % rows.len()];
            let prev = rows[(k + rows.len() - 1) % rows.len()];
            assert_eq!(s.next_match(r), Some(next));
            assert_eq!(s.prev_match(r), Some(prev));
        }
        let non_match = (0..400).find(|r| !s.is_match(*r)).unwrap();
        assert_eq!(s.ordinal(non_match), None);
        let after = rows
            .iter()
            .copied()
            .find(|&r| r > non_match)
            .or(Some(rows[0]));
        assert_eq!(s.next_match(non_match), after);
        assert_eq!(s.next_match(u32::MAX), Some(rows[0]));
        assert_eq!(s.prev_match(0), rows.last().copied());
    }

    #[test]
    fn the_numbers_of_the_matches_found_so_far_do_not_change_as_more_come() {
        let table = table(2000, &[100]);
        let mut s = CommitSearch::new();
        s.set_query("e");
        let mut known: Vec<RowIndex> = Vec::new();
        while !s.is_caught_up(&table) {
            s.advance(&table, 150);
            for (k, &r) in known.iter().enumerate() {
                assert_eq!(s.nth_match(k as u32), Some(r));
            }
            known = found(&s);
            assert!(s.scanned_rows() <= table.row_count());
        }
    }

    #[test]
    fn a_time_budget_always_makes_progress_and_a_row_budget_is_kept() {
        let table = table(5000, &[500]);
        let mut s = CommitSearch::new();
        s.set_query("fix");
        let step = s.advance(&table, 10);
        // The five authors of the first batch take five rows of the budget.
        assert_eq!((step.authors, step.rows), (5, 5), "{step:?}");
        let step = s.advance_within(&table, Duration::ZERO);
        assert!(step.rows > 0);
        while !s.is_caught_up(&table) {
            s.advance_within(&table, Duration::from_millis(1));
        }
        assert_eq!(found(&s), oracle(&table, "fix"));
        assert_eq!(s.advance(&table, 10), Advance::default());
    }

    #[test]
    fn a_huge_subject_is_not_scanned_whole_in_one_small_slice() {
        let mut builder = CommitBatchBuilder::new();
        let huge = "x".repeat(4 << 20);
        for i in 0..40u32 {
            builder.push(CommitView {
                id: oid(i),
                parents: &[],
                author_name: "n",
                author_email: "m",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject: if i % 10 == 3 { &huge } else { "small" },
            });
        }
        let mut table = CommitTable::new();
        table.append(builder.take_batch());
        let mut s = CommitSearch::new();
        s.set_query("needle");
        let mut slices = 0;
        while !s.is_caught_up(&table) {
            let step = s.advance(&table, 40);
            assert!(step.rows >= 1);
            slices += 1;
        }
        assert!(slices >= 4, "{slices} slices");
        assert_eq!(s.match_count(), 0);
    }

    #[test]
    fn many_authors_are_checked_a_slice_at_a_time() {
        let mut builder = CommitBatchBuilder::new();
        for i in 0..3000u32 {
            let name = format!("Person {i}");
            builder.push(CommitView {
                id: oid(i),
                parents: &[],
                author_name: &name,
                author_email: "p@example.com",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject: "s",
            });
        }
        let mut table = CommitTable::new();
        table.append(builder.take_batch());
        let mut s = CommitSearch::new();
        s.set_query("person 2999");
        let first = s.advance(&table, 100);
        assert!(first.rows <= 100);
        run(&mut s, &table, 100);
        assert_eq!(found(&s), [2999]);
        s.set_query("PERSON 29");
        run(&mut s, &table, 100);
        assert_eq!(found(&s), oracle(&table, "person 29"));
        assert_eq!(s.match_count(), 111);
    }

    /// The comparisons of one `advance` call, over a whole search, never more than this: eight
    /// comparisons for every byte a call may look at (`SLICE_BYTES` and one long subject).
    const STEP_WORK_LIMIT: u64 = 8 * (SLICE_BYTES as u64 + 6144);

    /// Runs the search in steps of up to 512 rows and returns the most comparisons any one step
    /// made; the result must be the oracle's.
    fn worst_step(table: &CommitTable, query: &str) -> u64 {
        let mut s = CommitSearch::new();
        s.set_query(query);
        let mut worst = 0;
        let mut guard = 0;
        crate::store::needle::take_work();
        while !s.is_caught_up(table) {
            let step = s.advance(table, 512);
            assert!(step.rows + step.authors > 0, "no progress");
            worst = worst.max(crate::store::needle::take_work());
            guard += 1;
            assert!(guard < 1_000_000);
        }
        assert_eq!(
            found(&s),
            oracle(table, query),
            "{} chars",
            query.chars().count()
        );
        worst
    }

    fn one_commit(builder: &mut CommitBatchBuilder, n: u32, name: &str, subject: &str) {
        builder.push(CommitView {
            id: oid(n),
            parents: &[],
            author_name: name,
            author_email: "e@example.com",
            author_time: 0,
            author_utc_offset_minutes: 0,
            subject,
        });
    }

    #[test]
    fn a_step_over_hostile_subjects_does_a_bounded_number_of_comparisons() {
        // Each case: the text of every subject, and the query for a length.
        type Case = (String, fn(usize) -> String);
        let cases: [Case; 3] = [
            ("é".repeat(1024), |n| format!("{}x", "é".repeat(n))),
            ("\u{fffd}".repeat(2048), |n| {
                format!("{}x", "\u{fffd}".repeat(n))
            }),
            ("x".repeat(2000), |n| format!("{}e", "x".repeat(n))),
        ];
        for (subject, query) in cases {
            let mut builder = CommitBatchBuilder::new();
            let mut table = CommitTable::new();
            for i in 0..40 {
                one_commit(&mut builder, i, "n", &subject);
            }
            table.append(builder.take_batch());
            for len in [16, 64, 255] {
                let worst = worst_step(&table, &query(len));
                assert!(
                    worst <= STEP_WORK_LIMIT,
                    "{len} chars: {worst} comparisons in one step, limit {STEP_WORK_LIMIT}"
                );
            }
        }
    }

    #[test]
    fn hostile_subjects_that_do_match_are_still_found() {
        let mut builder = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        for i in 0..40 {
            let end = if i % 2 == 0 { "e" } else { "y" };
            one_commit(&mut builder, i, "n", &format!("{}{end}", "x".repeat(1500)));
        }
        table.append(builder.take_batch());
        for query in [
            format!("{}e", "x".repeat(255)),
            format!("{}E", "X".repeat(200)),
        ] {
            let worst = worst_step(&table, &query);
            assert!(worst <= STEP_WORK_LIMIT, "{worst} comparisons");
            let mut s = CommitSearch::new();
            s.set_query(&query);
            run(&mut s, &table, 512);
            assert_eq!(s.match_count(), 20);
            assert!(s.is_match(0) && !s.is_match(1));
        }
    }

    #[test]
    fn a_step_over_hostile_long_authors_does_a_bounded_number_of_comparisons_and_the_search_completes(
    ) {
        let mut builder = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        for i in 0..2000u32 {
            let name = format!("{}{i}", "é".repeat(500));
            one_commit(&mut builder, i, &name, "s");
        }
        table.append(builder.take_batch());
        for len in [16, 255] {
            let worst = worst_step(&table, &format!("{}x", "é".repeat(len)));
            assert!(worst <= STEP_WORK_LIMIT, "{len} chars: {worst} comparisons");
        }
        // And a query that does match some of the long authors is still answered in full.
        let query = format!("{}19", "é".repeat(200));
        let worst = worst_step(&table, &query);
        assert!(worst <= STEP_WORK_LIMIT, "{worst} comparisons");
        let mut s = CommitSearch::new();
        s.set_query(&query);
        run(&mut s, &table, 512);
        assert_eq!(s.match_count(), 111); // the numbers 19, 190 to 199 and 1900 to 1999
    }

    /// The slowest single `advance_within(500 us)` call over a whole search, for hostile text
    /// (long subjects and authors of one repeated character, long queries of that character).
    /// Ignored (it times, it does not gate); run it in release mode, alone:
    ///
    /// ```sh
    /// cargo test -p gitmedussa-core --release --lib -- --ignored --nocapture hostile_text
    /// ```
    #[test]
    #[ignore = "a timing, run on request"]
    fn the_slowest_call_on_hostile_text() {
        let build = |name: &dyn Fn(u32) -> String, subject: &dyn Fn(u32) -> String| {
            let mut builder = CommitBatchBuilder::new();
            let mut table = CommitTable::new();
            for i in 0..4000u32 {
                one_commit(&mut builder, i, &name(i), &subject(i));
                if i % 1024 == 1023 {
                    table.append(builder.take_batch());
                }
            }
            table.append(builder.take_batch());
            table
        };
        let e = "é".repeat(255);
        type Case = (&'static str, CommitTable, String);
        let cases: [Case; 6] = [
            (
                "1,024 e-acute subjects",
                build(&|_| "n".into(), &|_| "é".repeat(1024)),
                format!("{e}x"),
            ),
            (
                "2,048 U+FFFD subjects",
                build(&|_| "n".into(), &|_| "\u{fffd}".repeat(2048)),
                format!("{}x", "\u{fffd}".repeat(255)),
            ),
            (
                "2,000-byte x subjects",
                build(&|_| "n".into(), &|_| "x".repeat(2000)),
                format!("{}e", "x".repeat(255)),
            ),
            (
                "2,000-byte e subjects",
                build(&|_| "n".into(), &|_| "e".repeat(2000)),
                format!("{}x", "e".repeat(255)),
            ),
            (
                "500-char authors",
                build(&|i| format!("{}{i}", "é".repeat(500)), &|_| "s".into()),
                format!("{e}x"),
            ),
            (
                "ordinary text",
                table(4000, &[1024]),
                "fix parser crash".to_string(),
            ),
        ];
        for (label, table, query) in &cases {
            let mut worst = std::time::Duration::ZERO;
            let mut total = std::time::Duration::ZERO;
            for _ in 0..5 {
                let mut s = CommitSearch::new();
                s.set_query(query);
                let started = Instant::now();
                while !s.is_caught_up(table) {
                    let call = Instant::now();
                    s.advance_within(table, std::time::Duration::from_micros(500));
                    worst = worst.max(call.elapsed());
                }
                total += started.elapsed();
            }
            eprintln!(
                "{label:<24} whole search {:>8.3} ms, slowest call {:>8.3} ms",
                total.as_secs_f64() * 1e3 / 5.0,
                worst.as_secs_f64() * 1e3
            );
        }
    }

    /// The search against the plain way: `commit(row)` for each row and the same matcher on each
    /// field. Ignored (it times, it does not gate); run it in release mode, alone:
    ///
    /// ```sh
    /// cargo test -p gitmedussa-core --release --lib -- --ignored --nocapture contiguous
    /// ```
    #[test]
    #[ignore = "a timing, run on request"]
    fn contiguous_scan_against_a_commit_per_row() {
        let table = table(100_000, &[4096]);
        let per_row = |needle: &Needle| -> Vec<RowIndex> {
            (0..table.row_count())
                .filter(|&r| {
                    let c = table.commit(r).unwrap();
                    needle.matches(c.subject)
                        || needle.matches(c.author_name)
                        || needle.matches(c.author_email)
                        || needle.is_hash_prefix_of(&c.id)
                })
                .collect()
        };
        fn best<F: FnMut() -> usize>(mut f: F) -> std::time::Duration {
            (0..7)
                .map(|_| {
                    let started = Instant::now();
                    std::hint::black_box(f());
                    started.elapsed()
                })
                .min()
                .unwrap()
        }
        for query in [
            "#99995",
            "typo",
            "fix",
            "e",
            "école",
            "grace hopper",
            "deadbeef",
        ] {
            let needle = Needle::new(query).unwrap();
            let engine = best(|| {
                let mut s = CommitSearch::new();
                s.set_query(query);
                run(&mut s, &table, 1 << 20);
                s.match_count() as usize
            });
            let plain = best(|| per_row(&needle).len());
            let mut s = CommitSearch::new();
            s.set_query(query);
            run(&mut s, &table, 1 << 20);
            assert_eq!(found(&s), per_row(&needle), "{query}");
            eprintln!(
                "{query:<14} {:>6} matches: search {:>7.3} ms, a commit per row {:>7.3} ms",
                s.match_count(),
                engine.as_secs_f64() * 1e3,
                plain.as_secs_f64() * 1e3
            );
        }
    }
}
