//! The long file of the blame benchmark: one text file of thousands of lines that many commits of
//! the trunk change, and that is moved to another folder once.
//!
//! It rides on commits the history already makes, so the commit count, the graph and every
//! author, date and message stay as they are. It has a random stream of its own, so no choice of
//! the history shifts when the file is switched on or off. Only the trunk (`main`) commits carry
//! it: a merge keeps the tree of its first parent, so a change made on a topic branch would never
//! reach `main`.

use crate::rng::Pcg32;

/// The stream number of the file's random sequence (the history uses another one).
const STREAM: u64 = 0x6c6f_6e67_6669_6c65;

/// A line of the file is one of a few shapes, filled from these words.
const NAMES: [&str; 24] = [
    "offset", "lane", "row", "span", "cursor", "origin", "extent", "slot", "anchor", "bucket",
    "column", "frame", "gap", "index", "limit", "margin", "node", "order", "phase", "queue",
    "range", "scale", "tick", "width",
];
const CALLS: [&str; 16] = [
    "measure", "place", "clamp", "advance", "resolve", "reserve", "settle", "commit", "project",
    "collect", "assign", "fold", "split", "bind", "probe", "emit",
];
const WORDS: [&str; 20] = [
    "keep", "the", "lane", "order", "stable", "when", "rows", "move", "before", "paint", "cached",
    "values", "must", "match", "after", "resize", "never", "empty", "first", "last",
];

/// What to put in the long file. The default is what the benchmark dataset has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LongFile {
    /// The path the file has at the end of the history (after the rename).
    pub path: String,
    /// The path the file has until the rename: the folder it was moved out of.
    pub old_path: String,
    /// Lines when the file is created, in the root commit. Edits keep it near this size.
    pub lines: u32,
    /// Of every thousand trunk commits (merges apart), how many change the file.
    pub edit_permille: u32,
}

impl Default for LongFile {
    /// About 5,000 lines, changed by about one trunk commit in five: with the 100,000-commit
    /// history that is about 2,000 commits, spread over the whole of it.
    fn default() -> Self {
        LongFile {
            path: "src/graph/layout.rs".to_owned(),
            old_path: "src/core/graph_layout.rs".to_owned(),
            lines: 5_000,
            edit_permille: 200,
        }
    }
}

/// What the generator made of the file (see [`crate::Summary::long_file`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LongFileSummary {
    /// The path at the head.
    pub path: String,
    /// The path before the rename, when the file was renamed.
    pub old_path: Option<String>,
    /// Lines at the head.
    pub lines: u32,
    /// Commits that change the file, the one that creates it and the one that renames it included.
    /// `git log --follow` of the path lists this many.
    pub commits: u32,
}

/// One change to write into a commit.
pub struct Change {
    /// A path to remove (the old path, in the commit that renames the file).
    pub delete: Option<String>,
    pub path: String,
    pub body: String,
}

pub struct LongFileState {
    cfg: LongFile,
    rng: Pcg32,
    lines: Vec<String>,
    created: bool,
    renamed: bool,
    revision: u32,
    commits: u32,
}

impl LongFileState {
    pub fn new(cfg: LongFile, seed: u64) -> Self {
        let mut s = LongFileState {
            rng: Pcg32::new(seed, STREAM),
            lines: Vec::with_capacity(cfg.lines as usize + 64),
            cfg,
            created: false,
            renamed: false,
            revision: 0,
            commits: 0,
        };
        for _ in 0..s.cfg.lines.max(1) {
            let line = s.new_line();
            s.lines.push(line);
        }
        s
    }

    /// The change that goes into the commit with `mark`, of `total` commits: the creation the
    /// first time, then (for a share of the calls) an edit of a few places, and the rename at the
    /// first edit at or after three tenths of the history.
    pub fn next(&mut self, mark: u32, total: u32) -> Option<Change> {
        if !self.created {
            self.created = true;
            return Some(self.change(None));
        }
        if !self.rng.permille(self.cfg.edit_permille) {
            return None;
        }
        self.edit();
        let rename = !self.renamed && u64::from(mark) * 10 >= u64::from(total) * 3;
        if rename {
            self.renamed = true;
            return Some(self.change(Some(self.cfg.old_path.clone())));
        }
        Some(self.change(None))
    }

    fn change(&mut self, delete: Option<String>) -> Change {
        self.commits += 1;
        let mut body = String::with_capacity(self.lines.len() * 40);
        for line in &self.lines {
            body.push_str(line);
            body.push('\n');
        }
        // Before the rename the file is at the old path.
        let path = if self.renamed {
            self.cfg.path.clone()
        } else {
            self.cfg.old_path.clone()
        };
        Change { delete, path, body }
    }

    pub fn summary(&self) -> LongFileSummary {
        LongFileSummary {
            path: if self.renamed {
                self.cfg.path.clone()
            } else {
                self.cfg.old_path.clone()
            },
            old_path: self.renamed.then(|| self.cfg.old_path.clone()),
            lines: self.lines.len() as u32,
            commits: self.commits,
        }
    }

    /// One to three places: replace a few lines, insert a few, or delete a few. Inserting and
    /// deleting are equally likely, so the file stays about as long as it began.
    fn edit(&mut self) {
        self.revision += 1;
        let mut changed = false;
        for _ in 0..1 + self.rng.below(3) {
            let at = self.rng.index(self.lines.len());
            let roll = self.rng.below(100);
            if roll < 70 {
                let count = (1 + self.rng.index(3)).min(self.lines.len() - at);
                for i in 0..count {
                    let line = self.new_line();
                    // A blank line that replaces a blank line is no change.
                    changed |= line != self.lines[at + i];
                    self.lines[at + i] = line;
                }
            } else if roll < 85 {
                for _ in 0..1 + self.rng.below(2) {
                    let line = self.new_line();
                    self.lines.insert(at, line);
                    changed = true;
                }
            } else if self.lines.len() > 100 {
                let count = (1 + self.rng.index(2)).min(self.lines.len() - at);
                self.lines.drain(at..at + count);
                changed = true;
            }
        }
        if !changed {
            // Every commit that is counted must change the file, or `git log` would not list it.
            let at = self.rng.index(self.lines.len());
            self.lines[at] = format!("// touched in r{}", self.revision);
        }
    }

    /// A line of invented code or comment. The revision number makes it differ from every line
    /// made before.
    fn new_line(&mut self) -> String {
        let indent = " ".repeat(4 * self.rng.index(3));
        let name = *self.rng.choose(&NAMES);
        let call = *self.rng.choose(&CALLS);
        let n = self.revision * 1000 + self.rng.below(1000);
        match self.rng.below(10) {
            0 => String::new(),
            1 | 2 => format!(
                "{indent}// {} {} {} {} (r{})",
                self.rng.choose(&WORDS),
                self.rng.choose(&WORDS),
                self.rng.choose(&WORDS),
                self.rng.choose(&WORDS),
                self.revision
            ),
            3 | 4 | 5 => format!("{indent}let {name}_{n} = {call}({name}, {n});"),
            6 | 7 => format!("{indent}self.{name}.{call}({n});"),
            8 => format!("{indent}if {name} > {n} {{ return {call}({name}); }}"),
            _ => format!("{indent}{name}_{n} += {call}(&{name}, {n}) as usize;"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> LongFile {
        LongFile {
            lines: 120,
            edit_permille: 1000,
            ..LongFile::default()
        }
    }

    /// Every change the generator counts must change the text, or the commit would leave the tree
    /// as it was and `git log -- path` would not list it. A replaced blank line replaced by another
    /// blank line is the way to get this wrong.
    #[test]
    fn every_counted_change_changes_the_text() {
        for seed in 1..=4 {
            let mut state = LongFileState::new(small(), seed);
            let mut last = state.next(1, 100_000).expect("the creation").body;
            for mark in 2..6_000 {
                let change = state.next(mark, 100_000).expect("every call edits");
                assert_ne!(change.body, last, "seed {seed}, call {mark}: no change");
                last = change.body;
            }
        }
    }

    #[test]
    fn the_summary_counts_the_creation_and_every_edit() {
        let mut state = LongFileState::new(small(), 1);
        for mark in 1..=50 {
            state.next(mark, 100);
        }
        assert_eq!(state.summary().commits, 50);
    }
}
