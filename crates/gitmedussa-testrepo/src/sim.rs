//! Decides what the history looks like and feeds it to the stream writer.
//!
//! The model: a trunk (`main`) and short-lived topic branches. Each step either opens a topic,
//! adds a commit to the trunk, or adds a commit to one of the open topics, chosen at random, so
//! commit dates interleave across branches. A finished topic is merged into the trunk (alone, or
//! with one to three other open topics in an octopus merge) or abandoned. Some topics are still
//! open when the commit budget runs out.

use std::io::{self, Write};

use crate::data::{
    Person, ACTIONS, AREAS, KINDS, OBJECTS, PEOPLE, QUALIFIERS, TERSE, TOPIC_PREFIXES,
};
use crate::longfile::{LongFileState, LongFileSummary};
use crate::rng::Pcg32;
use crate::stream::{CommitSpec, StreamWriter};
use crate::{Error, Options};

/// Hidden ref that receives every commit while the stream is written. It is deleted afterwards.
pub const CURSOR_REF: &str = "refs/synth/cursor";

/// 2020-03-02 08:30:00 UTC, the time of the first commit.
const EPOCH: i64 = 1_583_137_800;

/// Most topics open at the same time.
const MAX_OPEN_TOPICS: usize = 24;

/// What the stream contains, before Git has confirmed it.
#[derive(Default, Debug)]
pub struct Tally {
    pub commits: u32,
    pub merges: u32,
    pub octopus: u32,
    pub branches: u32,
    pub unmerged: u32,
    pub remotes: u32,
    pub tags: u32,
    pub annotated_tags: u32,
    pub authors: u32,
    pub long_file: Option<LongFileSummary>,
}

pub fn check(o: &Options) -> Result<(), Error> {
    if o.commits == 0 {
        return Err(Error::BadOptions("at least one commit is needed".into()));
    }
    if o.branches == 0 {
        return Err(Error::BadOptions(
            "at least one branch (main) is needed".into(),
        ));
    }
    Ok(())
}

#[derive(PartialEq, Clone, Copy)]
enum Fate {
    Land,
    Abandon,
}

struct Topic {
    name: String,
    tip: u32,
    before_tip: u32,
    left: u32,
    owner: usize,
    fate: Fate,
}

struct Beat {
    mark: u32,
    time: i64,
}

pub fn run<W: Write>(o: &Options, sink: W) -> io::Result<(Tally, W)> {
    let mut s = Sim::new(o, sink);
    s.build_history()?;
    s.publish_refs()?;
    let mut tally = s.tally;
    tally.long_file = s.long.as_ref().map(LongFileState::summary);
    let sink = s.out.finish()?;
    Ok((tally, sink))
}

struct Sim<'a, W: Write> {
    o: &'a Options,
    out: StreamWriter<W>,
    rng: Pcg32,
    clock: i64,
    tally: Tally,
    seen: [bool; PEOPLE.len()],
    topics: Vec<Topic>,
    open: Vec<usize>,
    abandoned: Vec<usize>,
    landed: Vec<usize>,
    trunk: Vec<Beat>,
    open_cap: usize,
    abandon_cap: usize,
    abandon_rate: u32,
    planned_abandons: usize,
    next_ticket: u32,
    next_pr: u32,
    /// The long file of the blame benchmark, when it is asked for.
    long: Option<LongFileState>,
}

impl<'a, W: Write> Sim<'a, W> {
    fn new(o: &'a Options, sink: W) -> Self {
        let others = o.branches as usize - 1;
        let open_cap = others
            .min(MAX_OPEN_TOPICS)
            .min((o.commits as usize / 40).max(1));
        let abandon_cap = (others - open_cap) / 2;
        let expected_topics = (o.commits / 10).max(1) as usize;
        let abandon_rate = (abandon_cap * 600 / expected_topics).min(1000) as u32;
        Sim {
            o,
            out: StreamWriter::new(sink),
            rng: Pcg32::new(o.seed, 0x6d65_6475),
            clock: EPOCH,
            tally: Tally::default(),
            seen: [false; PEOPLE.len()],
            topics: Vec::new(),
            open: Vec::new(),
            abandoned: Vec::new(),
            landed: Vec::new(),
            trunk: Vec::new(),
            open_cap,
            abandon_cap,
            abandon_rate,
            planned_abandons: 0,
            next_ticket: 100,
            next_pr: 40,
            long: o
                .long_file
                .clone()
                .map(|cfg| LongFileState::new(cfg, o.seed)),
        }
    }

    fn budget_spent(&self) -> bool {
        self.out.count() >= self.o.commits
    }

    fn trunk_tip(&self) -> u32 {
        self.trunk.last().expect("the root commit exists").mark
    }

    /// Index into `PEOPLE`; low indexes are drawn more often.
    fn draw_person(&mut self) -> usize {
        let a = self.rng.index(PEOPLE.len());
        let b = self.rng.index(PEOPLE.len());
        a.min(b)
    }

    fn subject(&mut self) -> String {
        let roll = self.rng.below(100);
        if roll < 5 {
            return (*self.rng.choose(&TERSE)).to_owned();
        }
        let action = *self.rng.choose(&ACTIONS);
        let object = *self.rng.choose(&OBJECTS);
        let mut s = if roll < 30 {
            let kind = *self.rng.choose(&KINDS);
            let area = *self.rng.choose(&AREAS);
            format!("{kind}({area}): {} {object}", action.to_lowercase())
        } else {
            format!("{action} {object}")
        };
        if self.rng.permille(350) {
            s.push_str(self.rng.choose(&QUALIFIERS));
        }
        if self.rng.permille(90) {
            let a2 = self.rng.choose(&ACTIONS).to_lowercase();
            let o2 = *self.rng.choose(&OBJECTS);
            s.push_str(&format!(
                " and {a2} {o2}, which the reviewers had asked for twice before this change"
            ));
        }
        if self.rng.permille(120) {
            s.push_str(&format!(" (#{})", 20 + self.rng.below(9_000)));
        }
        s
    }

    fn message(&mut self) -> String {
        let mut m = self.subject();
        if self.rng.permille(120) {
            let a = *self.rng.choose(&ACTIONS);
            let o = *self.rng.choose(&OBJECTS);
            m.push_str(&format!("\n\n{a} {o}.\nDetails are in the tracker."));
        }
        m
    }

    /// Writes one commit and returns its mark. Commits with a single parent change a small file;
    /// merges keep the tree of their first parent.
    fn write_commit(
        &mut self,
        parents: &[u32],
        author: usize,
        message: &str,
        touch_file: bool,
        long_file: bool,
    ) -> io::Result<u32> {
        let gap = 30
            + self.rng.below(2_000)
            + if self.rng.one_in(50) {
                self.rng.below(30_000)
            } else {
                0
            };
        self.clock += i64::from(gap);
        // About one commit in forty carries a clock that is badly behind.
        let author_time = if self.rng.one_in(40) {
            self.clock - 3_700 - i64::from(self.rng.below(150_000))
        } else {
            self.clock
        };
        let (committer, committer_time) = if self.rng.one_in(20) {
            let other = self.draw_person();
            (other, author_time + 120 + i64::from(self.rng.below(5_000)))
        } else {
            (author, author_time)
        };
        if !self.seen[author] {
            self.seen[author] = true;
            self.tally.authors += 1;
        }
        let mark = self.out.count() + 1;
        let path = format!("notes/n{}.txt", mark % 9);
        let body = format!("r{mark}\n");
        let total = self.o.commits;
        let long = if long_file {
            self.long.as_mut().and_then(|l| l.next(mark, total))
        } else {
            None
        };
        let spec = CommitSpec {
            author: &PEOPLE[author],
            author_time,
            committer: &PEOPLE[committer],
            committer_time,
            message,
            parents,
            change: touch_file.then_some((path.as_str(), body.as_str())),
            long_file: long.as_ref(),
        };
        let mark = self.out.commit(CURSOR_REF, &spec)?;
        self.tally.commits += 1;
        if parents.len() >= 2 {
            self.tally.merges += 1;
        }
        if parents.len() >= 3 {
            self.tally.octopus += 1;
        }
        Ok(mark)
    }

    fn push_trunk(&mut self, mark: u32) {
        self.trunk.push(Beat {
            mark,
            time: self.clock,
        });
    }

    fn build_history(&mut self) -> io::Result<()> {
        let root = self.write_commit(&[], 0, "Initial commit", true, true)?;
        self.push_trunk(root);
        while !self.budget_spent() {
            let wants_topic =
                self.open.len() < self.open_cap && (self.open.is_empty() || self.rng.permille(500));
            if wants_topic {
                self.open_topic()?;
            } else if self.open.is_empty() || self.rng.permille(130) {
                let who = self.draw_person();
                let msg = self.message();
                let tip = self.trunk_tip();
                let m = self.write_commit(&[tip], who, &msg, true, true)?;
                self.push_trunk(m);
            } else {
                let slot = self.rng.index(self.open.len());
                self.advance_topic(slot)?;
            }
        }
        Ok(())
    }

    fn open_topic(&mut self) -> io::Result<()> {
        // Usually fork from the newest trunk commit, otherwise from one of the recent ones.
        let base = if self.trunk.len() < 4 || self.rng.permille(650) {
            self.trunk_tip()
        } else {
            let window = self.trunk.len().min(400);
            self.trunk[self.trunk.len() - 1 - self.rng.index(window)].mark
        };
        self.next_ticket += 1 + self.rng.below(4);
        let prefix = *self.rng.choose(&TOPIC_PREFIXES);
        let area = *self.rng.choose(&AREAS);
        let name = format!("{prefix}/gm-{}-{area}", self.next_ticket);
        let owner = self.draw_person();
        let extra = if self.rng.one_in(12) {
            self.rng.below(35)
        } else {
            0
        };
        let length = 1 + self.rng.below(6) + self.rng.below(6) + extra;
        let fate =
            if self.planned_abandons < self.abandon_cap && self.rng.permille(self.abandon_rate) {
                self.planned_abandons += 1;
                Fate::Abandon
            } else {
                Fate::Land
            };
        let msg = self.message();
        let first = self.write_commit(&[base], owner, &msg, true, false)?;
        self.topics.push(Topic {
            name,
            tip: first,
            before_tip: 0,
            left: length - 1,
            owner,
            fate,
        });
        self.open.push(self.topics.len() - 1);
        Ok(())
    }

    fn advance_topic(&mut self, slot: usize) -> io::Result<()> {
        let id = self.open[slot];
        let author = if self.rng.permille(120) {
            self.draw_person()
        } else {
            self.topics[id].owner
        };
        let tip = self.topics[id].tip;
        let mark = if self.rng.permille(25) {
            // The author brings the trunk into the topic.
            let msg = format!("Merge main into {}", self.topics[id].name);
            let trunk = self.trunk_tip();
            self.write_commit(&[tip, trunk], author, &msg, false, false)?
        } else {
            let msg = self.message();
            self.write_commit(&[tip], author, &msg, true, false)?
        };
        let t = &mut self.topics[id];
        t.before_tip = t.tip;
        t.tip = mark;
        t.left = t.left.saturating_sub(1);
        if t.left == 0 && !self.budget_spent() {
            self.open.swap_remove(slot);
            self.conclude(id)?;
        }
        Ok(())
    }

    /// A topic is finished: park it or merge it into the trunk.
    fn conclude(&mut self, id: usize) -> io::Result<()> {
        if self.topics[id].fate == Fate::Abandon {
            self.abandoned.push(id);
            return Ok(());
        }
        let mut group = vec![id];
        let overdue = self.tally.octopus == 0 && self.out.count() >= self.o.commits / 10 * 6;
        if !self.open.is_empty() && (overdue || self.rng.permille(50)) {
            // One other topic makes a three-parent merge (with the trunk); two make it four.
            let extra = 1 + usize::from(self.rng.one_in(3));
            for _ in 0..extra.min(self.open.len()) {
                let pick = self.rng.index(self.open.len());
                group.push(self.open.swap_remove(pick));
            }
        }
        let mut parents = vec![self.trunk_tip()];
        parents.extend(group.iter().map(|&g| self.topics[g].tip));
        let msg = if group.len() > 1 {
            let quoted: Vec<String> = group
                .iter()
                .map(|&g| format!("'{}'", self.topics[g].name))
                .collect();
            format!("Merge branches {}", quoted.join(", "))
        } else if self.rng.permille(400) {
            format!("Merge branch '{}'", self.topics[id].name)
        } else {
            self.next_pr += 1 + self.rng.below(3);
            format!(
                "Merge pull request #{} from origin/{}",
                self.next_pr, self.topics[id].name
            )
        };
        let who = self.draw_person();
        let m = self.write_commit(&parents, who, &msg, false, false)?;
        self.push_trunk(m);
        self.landed.extend(group);
        Ok(())
    }

    /// Local branches, remote-tracking branches and tags.
    fn publish_refs(&mut self) -> io::Result<()> {
        let wanted = self.o.branches as usize - 1;
        let mut live: Vec<usize> = self.open.iter().chain(&self.abandoned).copied().collect();
        self.tally.unmerged = live.len() as u32;
        // Top up with merged topics that keep their branch, picked by a partial shuffle.
        let mut pool = std::mem::take(&mut self.landed);
        let take = wanted.saturating_sub(live.len()).min(pool.len());
        for i in 0..take {
            let j = i + self.rng.index(pool.len() - i);
            pool.swap(i, j);
        }
        live.extend_from_slice(&pool[..take]);
        let rest = &pool[take..];

        let main_tip = self.trunk_tip();
        self.out.point("refs/heads/main", main_tip)?;
        for &id in &live {
            self.out.point(
                &format!("refs/heads/{}", self.topics[id].name),
                self.topics[id].tip,
            )?;
        }
        self.tally.branches = 1 + live.len() as u32;

        // The remote's main is a few trunk commits behind.
        let lag = self.rng.index(4).min(self.trunk.len() - 1);
        let remote_main = self.trunk[self.trunk.len() - 1 - lag].mark;
        self.out.point("refs/remotes/origin/main", remote_main)?;
        let mut remotes = 1;
        for &id in &live {
            if self.rng.permille(330) {
                let t = &self.topics[id];
                let at = if t.before_tip != 0 && self.rng.permille(500) {
                    t.before_tip
                } else {
                    t.tip
                };
                self.out
                    .point(&format!("refs/remotes/origin/{}", t.name), at)?;
                remotes += 1;
            }
        }
        // Topics deleted locally but still on the remote.
        for &id in rest.iter().take(self.o.branches as usize / 8) {
            let t = &self.topics[id];
            self.out
                .point(&format!("refs/remotes/origin/{}", t.name), t.tip)?;
            remotes += 1;
        }
        self.tally.remotes = remotes;

        let count = (self.o.tags as usize).min(self.trunk.len());
        for i in 0..count {
            let beat = &self.trunk[(i + 1) * self.trunk.len() / (count + 1)];
            let name = format!("v2.{i}.{}", i % 3);
            if i % 2 == 1 {
                let tagger: &Person = &PEOPLE[i % PEOPLE.len()];
                self.out.annotated_tag(
                    &name,
                    beat.mark,
                    tagger,
                    beat.time + 600,
                    &format!("Release {name}"),
                )?;
                self.tally.annotated_tags += 1;
            } else {
                self.out.point(&format!("refs/tags/{name}"), beat.mark)?;
            }
            self.tally.tags += 1;
        }
        Ok(())
    }
}
