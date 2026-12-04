//! The simulation that decides the history and writes it as a `git fast-import` stream.

use std::io::{self, Write};

use crate::data::*;
use crate::rng::Rng;
use crate::{Error, Options};

/// Commits go to this scratch ref with explicit parents; the real refs are set at the end and the
/// scratch ref is deleted afterwards.
pub const SCRATCH_REF: &str = "refs/gen/w";

/// 2019-01-07 09:00:00 UTC.
const START_TIME: i64 = 1_546_851_600;

/// What the stream contains (before Git has confirmed it).
#[derive(Default, Clone, Debug)]
pub struct Stats {
    pub commits: u32,
    pub merges: u32,
    pub octopus: u32,
    pub branches: u32,
    pub unmerged: u32,
    pub remote_branches: u32,
    pub tags: u32,
    pub annotated_tags: u32,
    pub authors: u32,
}

struct Feature {
    name: String,
    head: u32,
    older: [u32; 2],
    remaining: u32,
    owner: usize,
}

pub fn validate(o: &Options) -> Result<(), Error> {
    if o.commits == 0 {
        return Err(Error::BadOptions("commits must be at least 1".into()));
    }
    if o.branches == 0 {
        return Err(Error::BadOptions(
            "branches must be at least 1 (main)".into(),
        ));
    }
    Ok(())
}

pub fn write_stream(o: &Options, out: &mut impl Write) -> io::Result<Stats> {
    let mut sim = Sim::new(o, out);
    sim.run()?;
    sim.write_refs()?;
    Ok(sim.stats)
}

struct Sim<'a, W: Write> {
    o: &'a Options,
    out: &'a mut W,
    rng: Rng,
    mark: u32,
    time: i64,
    stats: Stats,
    used_authors: [bool; AUTHORS.len()],
    features: Vec<Feature>,
    open: Vec<usize>,
    unmerged: Vec<usize>,
    merged: Vec<usize>,
    main_head: u32,
    main_history: Vec<u32>,
    names: std::collections::HashSet<String>,
    max_open: usize,
    unmerged_budget: usize,
    unmerged_per_thousand: u64,
    pull_request: u32,
}

impl<'a, W: Write> Sim<'a, W> {
    fn new(o: &'a Options, out: &'a mut W) -> Self {
        let others = o.branches.saturating_sub(1) as usize;
        let max_open = others.min(30).min((o.commits as usize / 40).max(1));
        let unmerged_budget = (others - max_open.min(others)) / 2;
        let expected_features = (u64::from(o.commits) / 11).max(1);
        let unmerged_per_thousand =
            ((unmerged_budget as u64 * 700) / expected_features).clamp(0, 1000);
        Sim {
            o,
            out,
            rng: Rng::new(o.seed ^ 0x6D65_6475_7373_6121),
            mark: 0,
            time: START_TIME,
            stats: Stats::default(),
            used_authors: [false; AUTHORS.len()],
            features: Vec::new(),
            open: Vec::new(),
            unmerged: Vec::new(),
            merged: Vec::new(),
            main_head: 0,
            main_history: Vec::new(),
            names: std::collections::HashSet::new(),
            max_open: if others == 0 { 0 } else { max_open },
            unmerged_budget,
            unmerged_per_thousand,
            pull_request: 100,
        }
    }

    fn full(&self) -> bool {
        self.mark >= self.o.commits
    }

    fn author(&mut self) -> usize {
        // Squaring the draw favours the first names: a few prolific authors, a long tail.
        let n = AUTHORS.len() as u64;
        let a = self.rng.below(n);
        ((a * a) / n) as usize
    }

    fn subject(&mut self) -> String {
        let r = self.rng.below(100);
        if r < 4 {
            return self.rng.pick(&SHORT).to_string();
        }
        let verb = *self.rng.pick(&VERBS);
        let thing = *self.rng.pick(&THINGS);
        let mut s = if r < 20 {
            let scope = *self.rng.pick(&NOUNS);
            let kind = *self
                .rng
                .pick(&["fix", "feat", "refactor", "perf", "docs", "test", "chore"]);
            format!("{kind}({scope}): {} {thing}", verb.to_lowercase())
        } else if r < 23 {
            format!("WIP: {verb} {thing}")
        } else {
            format!("{verb} {thing}")
        };
        if self.rng.chance(450) {
            s.push_str(self.rng.pick(&CONTEXTS));
        }
        if self.rng.chance(120) {
            let v2 = self.rng.pick(&VERBS).to_lowercase();
            let t2 = *self.rng.pick(&THINGS);
            s.push_str(&format!(
                ", and {v2} {t2} so that the behaviour matches what the documentation promises"
            ));
        }
        if self.rng.chance(150) {
            s.push_str(&format!(" (#{})", 10 + self.rng.below(9_990)));
        }
        s
    }

    fn message(&mut self) -> String {
        let mut m = self.subject();
        if self.rng.chance(150) {
            m.push_str("\n\n");
            m.push_str(&format!(
                "{} {}.\nSee the notes in the tracker.",
                self.rng.pick(&VERBS),
                self.rng.pick(&THINGS)
            ));
        }
        m
    }

    fn tz(minutes: i32) -> String {
        format!(
            "{}{:02}{:02}",
            if minutes < 0 { '-' } else { '+' },
            minutes.abs() / 60,
            minutes.abs() % 60
        )
    }

    /// Writes one commit and returns its mark. `files` says whether it changes a file (merges do
    /// not: their tree is their first parent's).
    fn commit(
        &mut self,
        parents: &[u32],
        author: usize,
        msg: &str,
        files: bool,
    ) -> io::Result<u32> {
        self.mark += 1;
        let m = self.mark;
        self.time += 20 + self.rng.below(4_400) as i64;
        // Clock skew: about 3 commits in 100 carry a date up to two days in the past.
        let when = if self.rng.chance(30) {
            self.time - 3_600 - self.rng.below(170_000) as i64
        } else {
            self.time
        };
        // Sometimes somebody else commits what the author wrote, a little later.
        let committer = if self.rng.chance(60) {
            self.author()
        } else {
            author
        };
        let commit_when = if committer == author {
            when
        } else {
            when + 60 + self.rng.below(7_200) as i64
        };
        for a in [author, committer] {
            if !self.used_authors[a] {
                self.used_authors[a] = true;
                self.stats.authors += 1;
            }
        }
        let (an, ae, at) = AUTHORS[author];
        let (cn, ce, ct) = AUTHORS[committer];
        let w = &mut *self.out;
        if parents.is_empty() {
            write!(w, "reset {SCRATCH_REF}\n\n")?;
        }
        write!(w, "commit {SCRATCH_REF}\nmark :{m}\n")?;
        writeln!(w, "author {an} <{ae}> {when} {}", Self::tz(at))?;
        writeln!(w, "committer {cn} <{ce}> {commit_when} {}", Self::tz(ct))?;
        write!(w, "data {}\n{msg}\n", msg.len() + 1)?;
        for (i, p) in parents.iter().enumerate() {
            writeln!(w, "{} :{p}", if i == 0 { "from" } else { "merge" })?;
        }
        if files {
            let body = format!("revision {m}\nseed {}\n", self.o.seed);
            write!(
                w,
                "M 100644 inline src/part{}.txt\ndata {}\n{body}\n",
                m % 12,
                body.len()
            )?;
        }
        writeln!(w)?;
        self.stats.commits += 1;
        if parents.len() >= 2 {
            self.stats.merges += 1;
        }
        if parents.len() >= 3 {
            self.stats.octopus += 1;
        }
        Ok(m)
    }

    fn main_commit(&mut self) -> io::Result<()> {
        let a = self.author();
        let msg = self.message();
        let parent = self.main_head;
        let m = self.commit(&[parent], a, &msg, true)?;
        self.main_head = m;
        self.main_history.push(m);
        Ok(())
    }

    fn unique_name(&mut self, a: &str, b: &str) -> String {
        let prefix = *self.rng.pick(&BRANCH_PREFIXES);
        let mut n = 1;
        loop {
            let name = if n == 1 {
                format!("{prefix}/{a}-{b}")
            } else {
                format!("{prefix}/{a}-{b}-{n}")
            };
            if self.names.insert(name.clone()) {
                return name;
            }
            n += 1;
        }
    }

    fn start_feature(&mut self) -> io::Result<()> {
        // Fork from main's tip, or from an older point so some lanes are long.
        let fork = if self.rng.chance(600) || self.main_history.len() < 4 {
            self.main_head
        } else {
            let span = self.main_history.len().min(600) as u64;
            self.main_history[self.main_history.len() - 1 - self.rng.below(span) as usize]
        };
        let adj = *self.rng.pick(&ADJECTIVES);
        let noun = *self.rng.pick(&NOUNS);
        let name = self.unique_name(adj, noun);
        let owner = self.author();
        let len = 1
            + self.rng.below(8)
            + self.rng.below(8)
            + if self.rng.chance(100) {
                self.rng.below(40)
            } else {
                0
            };
        let msg = self.message();
        let m = self.commit(&[fork], owner, &msg, true)?;
        self.features.push(Feature {
            name,
            head: m,
            older: [0; 2],
            remaining: (len - 1) as u32,
            owner,
        });
        self.open.push(self.features.len() - 1);
        Ok(())
    }

    fn feature_commit(&mut self, slot: usize) -> io::Result<()> {
        let f = self.open[slot];
        // Now and then the author brings main into the branch.
        let sync = self.rng.chance(25) && self.main_head != self.features[f].head;
        let owner = if self.rng.chance(150) {
            self.author()
        } else {
            self.features[f].owner
        };
        let (msg, parents, files) = if sync {
            (
                format!("Merge branch 'main' into {}", self.features[f].name),
                vec![self.features[f].head, self.main_head],
                false,
            )
        } else {
            (self.message(), vec![self.features[f].head], true)
        };
        let m = self.commit(&parents, owner, &msg, files)?;
        let feat = &mut self.features[f];
        feat.older = [feat.head, feat.older[0]];
        feat.head = m;
        feat.remaining = feat.remaining.saturating_sub(1);
        if feat.remaining == 0 && !self.full() {
            self.open.swap_remove(slot);
            self.finish(f)?;
        }
        Ok(())
    }

    /// A feature is done: leave it unmerged, or merge it into main, sometimes together with
    /// other open features in one octopus merge.
    fn finish(&mut self, f: usize) -> io::Result<()> {
        if self.unmerged.len() < self.unmerged_budget && self.rng.chance(self.unmerged_per_thousand)
        {
            self.unmerged.push(f);
            return Ok(());
        }
        let mut group = vec![f];
        let force = self.stats.octopus == 0 && self.mark >= self.o.commits / 10 * 6;
        if self.open.len() >= 2 && (force || self.rng.chance(30)) {
            let extra = 2 + self.rng.below(2) as usize;
            for _ in 0..extra.min(self.open.len()) {
                let s = self.rng.below(self.open.len() as u64) as usize;
                group.push(self.open.swap_remove(s));
            }
        }
        let mut parents = vec![self.main_head];
        parents.extend(group.iter().map(|&g| self.features[g].head));
        let msg = if group.len() == 1 {
            self.pull_request += 1 + self.rng.below(3) as u32;
            if self.rng.chance(500) {
                format!("Merge branch '{}'", self.features[f].name)
            } else {
                format!(
                    "Merge pull request #{} from {}",
                    self.pull_request, self.features[f].name
                )
            }
        } else {
            let names: Vec<String> = group
                .iter()
                .map(|&g| format!("'{}'", self.features[g].name))
                .collect();
            format!("Merge branches {}", names.join(", "))
        };
        let who = self.author();
        let m = self.commit(&parents, who, &msg, false)?;
        self.main_head = m;
        self.main_history.push(m);
        self.merged.extend(group);
        Ok(())
    }

    fn run(&mut self) -> io::Result<()> {
        let root = self.commit(&[], 0, "Initial commit", true)?;
        self.main_head = root;
        self.main_history.push(root);
        while !self.full() {
            if self.open.len() < self.max_open && (self.open.is_empty() || self.rng.chance(450)) {
                self.start_feature()?;
            } else if self.open.is_empty() || self.rng.chance(120) {
                self.main_commit()?;
            } else {
                let slot = self.rng.below(self.open.len() as u64) as usize;
                self.feature_commit(slot)?;
            }
        }
        Ok(())
    }

    /// Writes the refs: main, live branches, remote-tracking branches and tags.
    fn write_refs(&mut self) -> io::Result<()> {
        let o = self.o;
        let mut live: Vec<usize> = self.open.clone();
        live.extend(&self.unmerged);
        self.stats.unmerged = live.len() as u32;
        // Fill the rest from the merged branches, picked by shuffling with the seeded generator.
        let mut pool = std::mem::take(&mut self.merged);
        for i in (1..pool.len()).rev() {
            let j = self.rng.below(i as u64 + 1) as usize;
            pool.swap(i, j);
        }
        let wanted = (o.branches as usize).saturating_sub(1 + live.len());
        let take = wanted.min(pool.len());
        live.extend(pool.drain(..take));
        // Merged branches that are not live may still exist on the remote.
        let remote_only = pool.len().min((o.branches / 8) as usize);

        let out = &mut *self.out;
        writeln!(out, "reset refs/heads/main\nfrom :{}\n", self.main_head)?;
        for &f in &live {
            let f = &self.features[f];
            writeln!(out, "reset refs/heads/{}\nfrom :{}\n", f.name, f.head)?;
        }
        self.stats.branches = 1 + live.len() as u32;

        // origin/main lags a few commits behind.
        let lag = self.main_history.len().saturating_sub(1).min(3);
        let behind = self.main_history[self.main_history.len() - 1 - lag];
        writeln!(out, "reset refs/remotes/origin/main\nfrom :{behind}\n")?;
        let mut remotes = 1;
        for &f in &live {
            if self.rng.chance(300) {
                let f = &self.features[f];
                let at = if f.older[0] != 0 && self.rng.chance(500) {
                    f.older[0]
                } else {
                    f.head
                };
                writeln!(out, "reset refs/remotes/origin/{}\nfrom :{at}\n", f.name)?;
                remotes += 1;
            }
        }
        for &f in &pool[..remote_only] {
            let f = &self.features[f];
            writeln!(
                out,
                "reset refs/remotes/origin/{}\nfrom :{}\n",
                f.name, f.head
            )?;
            remotes += 1;
        }
        self.stats.remote_branches = remotes;

        let n = (o.tags as usize).min(self.main_history.len());
        for i in 0..n {
            let at = self.main_history[(i + 1) * self.main_history.len() / (n + 1)];
            let name = format!("v1.{i}.0");
            if i % 2 == 1 {
                let (tn, te, tz) = AUTHORS[i % AUTHORS.len()];
                let msg = format!("Release {name}\n");
                writeln!(out, "tag {name}\nfrom :{at}")?;
                writeln!(
                    out,
                    "tagger {tn} <{te}> {} {}",
                    START_TIME + i as i64 * 86_400,
                    Self::tz(tz)
                )?;
                write!(out, "data {}\n{msg}\n", msg.len())?;
                self.stats.annotated_tags += 1;
            } else {
                writeln!(out, "reset refs/tags/{name}\nfrom :{at}\n")?;
            }
            self.stats.tags += 1;
        }
        writeln!(out, "done")?;
        Ok(())
    }
}
