//! Deterministic synthetic repository generator, fed to `git fast-import`.
//!
//! See `README.md`, "Synthetic repository", for the shape of the history it produces.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::rng::Rng;

/// Generator settings.
#[derive(Clone, Debug)]
pub struct GenOptions {
    /// Total number of commits, merges included.
    pub commits: u32,
    /// Live local branches at the end (the design target is 300 to 500).
    pub branches: u32,
    /// Tags at the end.
    pub tags: u32,
    /// Random seed. Same seed and settings give the same commit ids.
    pub seed: u64,
    /// Run `git commit-graph write --reachable` afterwards.
    pub commit_graph: bool,
    /// The Git program.
    pub git: PathBuf,
    /// Extra environment variables for every Git process.
    pub extra_env: Vec<(OsString, OsString)>,
}

impl Default for GenOptions {
    fn default() -> Self {
        GenOptions {
            commits: 100_000,
            branches: 400,
            tags: 36,
            seed: 1,
            commit_graph: true,
            git: PathBuf::from("git"),
            extra_env: Vec::new(),
        }
    }
}

/// What the generated history contains.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GenStats {
    /// Commits written.
    pub commits: u32,
    /// Merge commits (two or more parents).
    pub merges: u32,
    /// Octopus merges (three or more parents).
    pub octopus: u32,
    /// Root commits.
    pub roots: u32,
    /// Live local branches.
    pub branches: u32,
    /// Remote-tracking branches (`refs/remotes/origin/*`).
    pub remote_branches: u32,
    /// Tags.
    pub tags: u32,
    /// Live branches that were never merged anywhere.
    pub unmerged_branches: u32,
}

/// Result of [`generate_repo`].
#[derive(Clone, Copy, Debug)]
pub struct GenReport {
    /// History statistics.
    pub stats: GenStats,
    /// Time spent generating and importing the history.
    pub import: Duration,
    /// Time spent writing the commit-graph, if requested.
    pub commit_graph: Option<Duration>,
    /// Total time.
    pub total: Duration,
}

/// Why generation failed.
#[derive(Debug)]
pub enum GenError {
    /// I/O error (starting Git, writing its input).
    Io(std::io::Error),
    /// A Git command failed.
    Git { command: String, stderr: String },
}

impl std::fmt::Display for GenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GenError::Io(e) => write!(f, "{e}"),
            GenError::Git { command, stderr } => {
                write!(f, "git {command} failed: {}", stderr.trim())
            }
        }
    }
}

impl std::error::Error for GenError {}

impl From<std::io::Error> for GenError {
    fn from(e: std::io::Error) -> Self {
        GenError::Io(e)
    }
}

/// Writes the complete `git fast-import` stream for `options` to `out`.
pub fn write_stream(options: &GenOptions, out: &mut impl Write) -> std::io::Result<GenStats> {
    let mut sim = Sim::new(options, out);
    sim.run()?;
    sim.finish()?;
    Ok(sim.stats)
}

/// Creates a new repository in `dir` (created if missing; must not already be a repository) and
/// fills it with the synthetic history.
pub fn generate_repo(dir: &Path, options: &GenOptions) -> Result<GenReport, GenError> {
    let t0 = Instant::now();
    std::fs::create_dir_all(dir)?;
    run_git(
        dir,
        options,
        &[
            "init",
            "-q",
            "--initial-branch=main",
            "--object-format=sha1",
            ".",
        ],
    )?;

    let mut child = git_command(dir, options)
        .args(["fast-import", "--quiet", "--done"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let stats = {
        let stdin = child.stdin.take().expect("piped stdin");
        let mut w = std::io::BufWriter::with_capacity(1 << 20, stdin);
        let stats = write_stream(options, &mut w);
        let flushed = w.flush();
        drop(w);
        match (stats, flushed) {
            (Ok(s), Ok(())) => Ok(s),
            (Err(e), _) | (_, Err(e)) => Err(e),
        }
    };
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(GenError::Git {
            command: "fast-import".into(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    let stats = stats?;
    run_git(dir, options, &["update-ref", "-d", SCRATCH_REF])?;
    run_git(dir, options, &["pack-refs", "--all"])?;
    let import = t0.elapsed();
    let commit_graph = if options.commit_graph {
        let t1 = Instant::now();
        run_git(dir, options, &["commit-graph", "write", "--reachable"])?;
        Some(t1.elapsed())
    } else {
        None
    };
    Ok(GenReport {
        stats,
        import,
        commit_graph,
        total: t0.elapsed(),
    })
}

fn git_command(dir: &Path, options: &GenOptions) -> Command {
    let mut c = Command::new(&options.git);
    c.arg("-C").arg(dir);
    c.envs(
        options
            .extra_env
            .iter()
            .map(|(k, v)| (k.as_os_str(), v.as_os_str())),
    );
    c
}

fn run_git(dir: &Path, options: &GenOptions, args: &[&str]) -> Result<(), GenError> {
    let out = git_command(dir, options)
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(GenError::Git {
            command: args.join(" "),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

/// Every commit is written to this scratch ref with explicit parents; the real refs are set at
/// the end and the scratch ref is deleted.
const SCRATCH_REF: &str = "refs/gen/w";

/// 2019-01-07 09:00:00 UTC.
const START_TIME: i64 = 1_546_851_600;

/// Fictional authors: name, email, handle, UTC offset in minutes. Emails use reserved example
/// domains. The list mixes scripts, diacritics, apostrophes, hyphens, multi-part and one-word
/// names, and a bot.
const AUTHORS: [(&str, &str, &str, i16); 40] = [
    ("Ada Okafor", "ada.okafor@example.com", "adaok", 60),
    ("Bjørn Halvorsen", "bjorn@example.org", "bhalvorsen", 60),
    ("Chloé Moreau", "chloe.moreau@example.net", "cmoreau", 60),
    ("Dmitri Volkov", "dvolkov@example.com", "dvolkov", 180),
    ("Emeka Nwosu", "emeka.nwosu@example.com", "emekan", 60),
    (
        "Fatima Al-Sayed",
        "fatima.alsayed@example.org",
        "fatima-as",
        240,
    ),
    ("Grace Liu", "grace.liu@example.com", "gliu", 480),
    ("Hiroshi Tanaka", "h.tanaka@example.jp", "htanaka", 540),
    ("Isabela Rocha", "isabela@example.com.br", "irocha", -180),
    ("Jakub Nowak", "jakub.nowak@example.pl", "jnowak", 60),
    ("Kavya Raman", "kavya.raman@example.in", "kavyar", 330),
    ("Liam O'Connor", "liam.oconnor@example.ie", "loconnor", 0),
    ("María José García", "mj.garcia@example.es", "mjgarcia", 60),
    ("Nils Lindqvist", "nils@example.se", "nlindqvist", 60),
    (
        "Olga Petrenko",
        "olga.petrenko@example.com",
        "opetrenko",
        120,
    ),
    ("Pedro Alves", "pedro.alves@example.pt", "palves", 0),
    ("Quinn Harper", "quinn@example.com", "qharper", -300),
    ("Rania Haddad", "rania.haddad@example.org", "rhaddad", 120),
    ("Søren Kjær", "soren.kjaer@example.dk", "skjaer", 60),
    ("Tomás Ortega", "tomas.ortega@example.mx", "tortega", -360),
    ("Uma Venkatesh", "uma.v@example.in", "umav", 330),
    ("Viktor Szabó", "viktor.szabo@example.hu", "vszabo", 60),
    ("温 晓明", "wen.xiaoming@example.cn", "wenxm", 480),
    ("Xavier Dubois", "xavier.dubois@example.fr", "xdubois", 60),
    ("Yara Costa", "yara.costa@example.com", "ycosta", -180),
    ("Zainab Bello", "zainab.bello@example.ng", "zbello", 60),
    (
        "Ahmet Yılmaz",
        "ahmet.yilmaz@example.com.tr",
        "ayilmaz",
        180,
    ),
    (
        "Inés Fernández",
        "ines.fernandez@example.ar",
        "ifernandez",
        -180,
    ),
    ("Jean-Luc Martin", "jl.martin@example.fr", "jlmartin", 60),
    ("佐藤 恵子", "keiko.sato@example.jp", "ksato", 540),
    ("Lars van der Berg", "lars.vdberg@example.nl", "lvdberg", 60),
    ("Mei-Ling Chen", "meiling.chen@example.tw", "mlchen", 480),
    ("Noah Fischer", "noah.fischer@example.de", "nfischer", 60),
    ("Priya Natarajan", "priya.n@example.com", "priyan", -420),
    (
        "Rafael Mendes",
        "12345678+rmendes@users.noreply.example.com",
        "rmendes",
        -180,
    ),
    ("Саша Иванова", "sasha.ivanova@example.ru", "sivanova", 180),
    (
        "Thandiwe Dlamini",
        "thandiwe@example.co.za",
        "tdlamini",
        120,
    ),
    ("Ulrich Becker", "ulrich.becker@example.de", "ubecker", 60),
    ("valentina", "valentina.russo.dev@example.it", "vrusso", 60),
    ("build-bot", "build-bot@ci.example.com", "build-bot", 0),
];

const VERBS: [&str; 30] = [
    "Add",
    "Fix",
    "Update",
    "Remove",
    "Refactor",
    "Improve",
    "Simplify",
    "Rename",
    "Move",
    "Document",
    "Optimise",
    "Handle",
    "Support",
    "Prevent",
    "Avoid",
    "Clean up",
    "Extract",
    "Inline",
    "Bump",
    "Allow",
    "Disable",
    "Enable",
    "Speed up",
    "Guard against",
    "Log",
    "Test",
    "Validate",
    "Cache",
    "Reduce",
    "Restore",
];

const OBJECTS: [&str; 36] = [
    "the diff parser",
    "commit graph rendering",
    "branch label layout",
    "avatar loading",
    "the settings dialog",
    "the remote fetch timeout",
    "SSH key handling",
    "merge conflict markers",
    "the stash list",
    "file history pagination",
    "blame annotations",
    "the credential prompt",
    "toolbar icons",
    "keyboard shortcuts",
    "dark theme colours",
    "the fuzzy finder",
    "rebase todo editing",
    "tag creation",
    "the status bar",
    "lane colour assignment",
    "the repository tab strip",
    "hunk staging",
    "line staging",
    "the commit message editor",
    "word-level diff",
    "the left panel filter",
    "branch folders",
    "undo and redo",
    "the context menu",
    "drag and drop onto branches",
    "push progress reporting",
    "the welcome screen",
    "config file parsing",
    "path quoting",
    "the file watcher",
    "error reporting",
];

const DETAILS: [&str; 16] = [
    " when the repository is empty",
    " on Windows",
    " for detached HEAD",
    " in large repositories",
    " after a failed push",
    " with non-ASCII paths",
    " during an interactive rebase",
    " on high-DPI displays",
    " when the index is locked",
    " for octopus merges",
    " behind a proxy",
    " on macOS",
    " with CRLF line endings",
    " for submodules",
    " when offline",
    " after resizing the window",
];

const SHORT: [&str; 8] = [
    "Fix typo",
    "wip",
    "Fix tests",
    "Formatting",
    "Address review comments",
    "Oops",
    "Lint",
    "More tests",
];

const ADJECTIVES: [&str; 20] = [
    "quick",
    "lazy",
    "shiny",
    "async",
    "faster",
    "safer",
    "new",
    "better",
    "smart",
    "compact",
    "inline",
    "nested",
    "stable",
    "partial",
    "incremental",
    "streamed",
    "cached",
    "virtual",
    "native",
    "secure",
];

const NOUNS: [&str; 30] = [
    "graph",
    "diff",
    "blame",
    "stash",
    "rebase",
    "toolbar",
    "sidebar",
    "avatar",
    "search",
    "finder",
    "palette",
    "tabs",
    "history",
    "merge",
    "conflict",
    "remote",
    "fetch",
    "push",
    "credentials",
    "theme",
    "layout",
    "status",
    "index",
    "hunk",
    "staging",
    "tags",
    "settings",
    "shortcuts",
    "onboarding",
    "watcher",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Main,
    Develop,
    Feature,
    Release,
    Hotfix,
    Orphan,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Long-lived (main, develop, the orphan branch).
    Long,
    /// Receiving commits.
    Open,
    /// Finished, waiting to be merged in an octopus.
    Pending,
    Merged,
    Abandoned,
}

struct Branch {
    name: String,
    kind: Kind,
    state: State,
    head: u32,
    /// Earlier heads, newest first (0 = none), for remote branches that lag behind.
    prev: [u32; 3],
    remaining: u32,
    parent_feature: Option<usize>,
    long_running: bool,
    owner: usize,
}

struct Sim<'a, W: Write> {
    o: &'a GenOptions,
    out: &'a mut W,
    rng: Rng,
    mark: u32,
    time: i64,
    stats: GenStats,
    branches: Vec<Branch>,
    names: HashSet<String>,
    open: Vec<usize>,
    pending: Vec<usize>,
    octopus_size: usize,
    release: Option<usize>,
    hotfix: Option<usize>,
    orphan: Option<usize>,
    /// (name, mark, annotated, time)
    tags: Vec<(String, u32, bool, i64)>,
    version: (u32, u32, u32),
    main_history: Vec<u32>,
    abandoned: u32,
    abandon_cap: u32,
    abandon_p: f64,
    open_target: usize,
    pull_request: u32,
}

const MAIN: usize = 0;
const DEVELOP: usize = 1;

impl<'a, W: Write> Sim<'a, W> {
    fn new(o: &'a GenOptions, out: &'a mut W) -> Self {
        let b = o.branches.max(1);
        let abandon_cap = b / 8;
        let expected_features = (o.commits as f64 / 11.0).max(1.0);
        Sim {
            o,
            out,
            rng: Rng::new(o.seed ^ 0x6D65_6475_7373_6121),
            mark: 0,
            time: START_TIME,
            stats: GenStats::default(),
            branches: Vec::new(),
            names: HashSet::new(),
            open: Vec::new(),
            pending: Vec::new(),
            octopus_size: 3,
            release: None,
            hotfix: None,
            orphan: None,
            tags: Vec::new(),
            version: (1, 0, 0),
            main_history: Vec::new(),
            abandoned: 0,
            abandon_cap,
            abandon_p: (abandon_cap as f64 / expected_features * 1.5).min(0.5),
            open_target: (b as usize / 4).clamp(1, 30),
            pull_request: 100,
        }
    }

    fn full(&self) -> bool {
        self.mark >= self.o.commits
    }

    fn author(&mut self) -> usize {
        // Skewed towards the start of the list: a few prolific authors, a long tail.
        let a = self.rng.below(AUTHORS.len() as u64 - 1);
        let b = self.rng.below(AUTHORS.len() as u64 - 1);
        a.min(b) as usize
    }

    fn add_branch(
        &mut self,
        name: String,
        kind: Kind,
        state: State,
        head: u32,
        owner: usize,
    ) -> usize {
        self.names.insert(name.clone());
        self.branches.push(Branch {
            name,
            kind,
            state,
            head,
            prev: [0; 3],
            remaining: 0,
            parent_feature: None,
            long_running: false,
            owner,
        });
        self.branches.len() - 1
    }

    fn unique(&mut self, base: String) -> String {
        if !self.names.contains(&base) {
            return base;
        }
        let mut k = 2;
        loop {
            let n = format!("{base}-{k}");
            if !self.names.contains(&n) {
                return n;
            }
            k += 1;
        }
    }

    fn subject(&mut self) -> String {
        let r = self.rng.below(100);
        if r < 4 {
            return self.rng.pick(&SHORT).to_string();
        }
        let verb = *self.rng.pick(&VERBS);
        let object = *self.rng.pick(&OBJECTS);
        let mut s = if r < 18 {
            let scope = *self.rng.pick(&NOUNS);
            let kind = *self
                .rng
                .pick(&["fix", "feat", "refactor", "perf", "docs", "test", "chore"]);
            format!("{kind}({scope}): {} {object}", verb.to_lowercase())
        } else if r < 21 {
            format!("WIP: {verb} {object}")
        } else {
            format!("{verb} {object}")
        };
        if self.rng.chance(0.45) {
            s.push_str(self.rng.pick(&DETAILS));
        }
        if self.rng.chance(0.12) {
            let v2 = self.rng.pick(&VERBS).to_lowercase();
            let o2 = *self.rng.pick(&OBJECTS);
            s.push_str(&format!(
                ", and {v2} {o2} so that the behaviour matches the documentation"
            ));
        }
        if self.rng.chance(0.15) {
            s.push_str(&format!(" (#{})", self.rng.range(10, 9_999)));
        }
        if self.rng.chance(0.02) {
            s = format!("Revert \"{s}\"");
        }
        s
    }

    fn commit(&mut self, parents: &[u32], author: usize, msg: &str) -> std::io::Result<u32> {
        self.mark += 1;
        let m = self.mark;
        self.time += 20 + self.rng.below(4_400) as i64;
        let (name, email, _, tz) = AUTHORS[author];
        let tz = format!(
            "{}{:02}{:02}",
            if tz < 0 { '-' } else { '+' },
            tz.abs() / 60,
            tz.abs() % 60
        );
        let w = &mut *self.out;
        if parents.is_empty() {
            write!(w, "reset {SCRATCH_REF}\n\n")?;
        }
        write!(w, "commit {SCRATCH_REF}\nmark :{m}\n")?;
        writeln!(w, "author {name} <{email}> {} {tz}", self.time)?;
        writeln!(w, "committer {name} <{email}> {} {tz}", self.time)?;
        write!(w, "data {}\n{msg}\n", msg.len() + 1)?;
        for (i, p) in parents.iter().enumerate() {
            writeln!(w, "{} :{p}", if i == 0 { "from" } else { "merge" })?;
        }
        if parents.len() < 2 {
            let content = format!("{m}\n");
            write!(
                w,
                "M 100644 inline file.txt\ndata {}\n{content}\n",
                content.len()
            )?;
        }
        writeln!(w)?;
        self.stats.commits += 1;
        match parents.len() {
            0 => self.stats.roots += 1,
            1 => {}
            n => {
                self.stats.merges += 1;
                if n >= 3 {
                    self.stats.octopus += 1;
                }
            }
        }
        Ok(m)
    }

    fn set_head(&mut self, b: usize, m: u32) {
        let br = &mut self.branches[b];
        br.prev = [br.head, br.prev[0], br.prev[1]];
        br.head = m;
        if b == MAIN {
            self.main_history.push(m);
        }
    }

    fn run(&mut self) -> std::io::Result<()> {
        if self.o.commits == 0 {
            return Ok(());
        }
        let root = self.commit(&[], 0, "Initial commit")?;
        let main = self.add_branch("main".into(), Kind::Main, State::Long, 0, 0);
        self.set_head(main, root);
        let develop = self.add_branch("develop".into(), Kind::Develop, State::Long, root, 0);
        debug_assert_eq!((main, develop), (MAIN, DEVELOP));
        let releases = self.o.tags as u64 + 2;
        let release_every = (self.o.commits as u64 / releases).max(40) as u32;
        let mut next_release = release_every;
        let orphan_at = self.o.commits / 10 * 3;

        while !self.full() {
            if self.mark >= next_release && self.release.is_none() {
                self.start_release();
                next_release += release_every;
            }
            if self.hotfix.is_none() && self.rng.chance(0.002) {
                self.start_hotfix();
            }
            if self.orphan.is_none() && self.mark >= orphan_at && self.o.commits >= 50 {
                let m = self.commit(&[], 1, "Initial site")?;
                let b = self.add_branch("gh-pages".into(), Kind::Orphan, State::Long, 0, 1);
                self.set_head(b, m);
                self.orphan = Some(b);
                continue;
            }
            while self.open.len() < self.open_target && self.rng.chance(0.3) {
                self.start_feature();
            }
            let target = self.pick_target();
            self.commit_on(target)?;
        }
        Ok(())
    }

    fn pick_target(&mut self) -> usize {
        // Weights in tenths.
        let mut total: u64 = 12 + 1; // develop 1.2, main 0.1
        total += self.open.len() as u64 * 10;
        if self.release.is_some() {
            total += 30;
        }
        if self.hotfix.is_some() {
            total += 40;
        }
        if self.orphan.is_some() {
            total += 1;
        }
        let mut x = self.rng.below(total);
        if x < 12 {
            return DEVELOP;
        }
        x -= 12;
        if x < 1 {
            return MAIN;
        }
        x -= 1;
        if (x as usize) < self.open.len() * 10 {
            return self.open[x as usize / 10];
        }
        x -= self.open.len() as u64 * 10;
        if let Some(r) = self.release {
            if x < 30 {
                return r;
            }
            x -= 30;
        }
        if let Some(h) = self.hotfix {
            if x < 40 {
                return h;
            }
        }
        self.orphan.unwrap_or(DEVELOP)
    }

    fn commit_on(&mut self, b: usize) -> std::io::Result<()> {
        let br = &self.branches[b];
        let (head, owner, long_running, name) =
            (br.head, br.owner, br.long_running, br.name.clone());
        let m = if long_running && self.rng.chance(0.04) && self.branches[DEVELOP].head != head {
            let msg = format!("Merge branch 'develop' into {name}");
            let dev = self.branches[DEVELOP].head;
            self.commit(&[head, dev], owner, &msg)?
        } else {
            let author = if self.rng.chance(0.8) && b > DEVELOP {
                owner
            } else {
                self.author()
            };
            let msg = self.subject();
            self.commit(&[head], author, &msg)?
        };
        self.set_head(b, m);
        let br = &mut self.branches[b];
        if matches!(br.kind, Kind::Feature | Kind::Release | Kind::Hotfix) {
            br.remaining = br.remaining.saturating_sub(1);
            if br.remaining == 0 {
                match br.kind {
                    Kind::Feature => self.finish_feature(b)?,
                    Kind::Release => self.finish_release(b)?,
                    _ => self.finish_hotfix(b)?,
                }
            }
        }
        Ok(())
    }

    fn start_feature(&mut self) {
        let r = self.rng.below(100);
        let (base, parent) = if r < 85 || self.open.is_empty() {
            (self.branches[DEVELOP].head, None)
        } else if r < 95 {
            let p = *self.rng.pick(&self.open);
            (self.branches[p].head, Some(p))
        } else {
            (self.branches[MAIN].head, None)
        };
        let owner = self.author();
        let adjective = *self.rng.pick(&ADJECTIVES);
        let noun = *self.rng.pick(&NOUNS);
        let prefix = match self.rng.below(20) {
            0..=11 => "feature/".to_string(),
            12..=15 => "bugfix/".to_string(),
            16..=17 => format!("user/{}/", AUTHORS[owner].2),
            18 => "chore/".to_string(),
            _ => "experiment/".to_string(),
        };
        let name = self.unique(format!("{prefix}{adjective}-{noun}"));
        let b = self.add_branch(name, Kind::Feature, State::Open, base, owner);
        let len = match self.rng.below(100) {
            0..=89 => self.rng.range(1, 6),
            90..=97 => self.rng.range(10, 40),
            _ => {
                self.branches[b].long_running = true;
                self.rng.range(100, 400)
            }
        };
        self.branches[b].remaining = len as u32;
        self.branches[b].parent_feature = parent;
        self.open.push(b);
    }

    fn start_release(&mut self) {
        let (major, minor, _) = self.version;
        let (major, minor) = if minor >= 5 {
            (major + 1, 0)
        } else {
            (major, minor + 1)
        };
        self.version = (major, minor, 0);
        let name = self.unique(format!("release/{major}.{minor}"));
        let head = self.branches[DEVELOP].head;
        let b = self.add_branch(name, Kind::Release, State::Open, head, 1);
        self.branches[b].remaining = self.rng.range(2, 8) as u32;
        self.release = Some(b);
    }

    fn start_hotfix(&mut self) {
        let (major, minor, patch) = self.version;
        self.version = (major, minor, patch + 1);
        let name = self.unique(format!("hotfix/{major}.{minor}.{}", patch + 1));
        let head = self.branches[MAIN].head;
        let owner = self.author();
        let b = self.add_branch(name, Kind::Hotfix, State::Open, head, owner);
        self.branches[b].remaining = self.rng.range(1, 3) as u32;
        self.hotfix = Some(b);
    }

    fn merge_into(
        &mut self,
        target: usize,
        from: &[usize],
        author: usize,
        msg: &str,
    ) -> std::io::Result<bool> {
        if self.full() {
            return Ok(false);
        }
        let mut parents = vec![self.branches[target].head];
        parents.extend(from.iter().map(|&f| self.branches[f].head));
        let m = self.commit(&parents, author, msg)?;
        self.set_head(target, m);
        Ok(true)
    }

    fn finish_feature(&mut self, f: usize) -> std::io::Result<()> {
        self.open.retain(|&x| x != f);
        if self.abandoned < self.abandon_cap && self.rng.chance(self.abandon_p) {
            self.branches[f].state = State::Abandoned;
            self.abandoned += 1;
            return Ok(());
        }
        let name = self.branches[f].name.clone();
        let owner = self.branches[f].owner;
        if let Some(p) = self.branches[f]
            .parent_feature
            .filter(|&p| self.branches[p].state == State::Open)
        {
            let msg = format!("Merge branch '{name}' into {}", self.branches[p].name);
            if self.merge_into(p, &[f], owner, &msg)? {
                self.branches[f].state = State::Merged;
            }
            return Ok(());
        }
        // Octopus merges are paced: about one per `octopus_every` commits, at least two.
        let octopus_every = self.o.commits / (self.o.commits / 2_500).max(2);
        let behind = (self.stats.octopus as u64 + 1) * octopus_every as u64
            <= self.mark as u64 + octopus_every as u64 / 2;
        if behind && self.rng.chance(0.5) {
            self.branches[f].state = State::Pending;
            self.pending.push(f);
            if self.pending.len() >= self.octopus_size {
                let group = std::mem::take(&mut self.pending);
                let names: Vec<String> = group
                    .iter()
                    .map(|&g| format!("'{}'", self.branches[g].name))
                    .collect();
                let (last, rest) = names.split_last().unwrap();
                let msg = format!("Merge branches {} and {last} into develop", rest.join(", "));
                if self.merge_into(DEVELOP, &group, owner, &msg)? {
                    for g in group {
                        self.branches[g].state = State::Merged;
                    }
                } else {
                    self.pending = group;
                }
                self.octopus_size = self.rng.range(3, 5) as usize;
            }
            return Ok(());
        }
        let msg = if self.rng.chance(0.4) {
            self.pull_request += self.rng.range(1, 4) as u32;
            format!(
                "Merge pull request #{} from {}/{name}",
                self.pull_request, AUTHORS[owner].2
            )
        } else {
            format!("Merge branch '{name}' into develop")
        };
        if self.merge_into(DEVELOP, &[f], owner, &msg)? {
            self.branches[f].state = State::Merged;
        }
        Ok(())
    }

    fn finish_release(&mut self, r: usize) -> std::io::Result<()> {
        self.release = None;
        let name = self.branches[r].name.clone();
        if !self.merge_into(MAIN, &[r], 1, &format!("Merge branch '{name}' into main"))? {
            return Ok(());
        }
        self.branches[r].state = State::Merged;
        if (self.tags.len() as u32) < self.o.tags {
            let (major, minor, _) = self.version;
            let annotated = self.rng.below(3) < 2;
            let head = self.branches[MAIN].head;
            self.tags
                .push((format!("v{major}.{minor}.0"), head, annotated, self.time));
        }
        // Back-merges are done by the CI bot, the last author.
        self.merge_into(
            DEVELOP,
            &[MAIN],
            AUTHORS.len() - 1,
            "Merge branch 'main' into develop",
        )?;
        Ok(())
    }

    fn finish_hotfix(&mut self, h: usize) -> std::io::Result<()> {
        self.hotfix = None;
        let name = self.branches[h].name.clone();
        let owner = self.branches[h].owner;
        if !self.merge_into(
            MAIN,
            &[h],
            owner,
            &format!("Merge branch '{name}' into main"),
        )? {
            return Ok(());
        }
        self.branches[h].state = State::Merged;
        self.merge_into(
            DEVELOP,
            &[h],
            owner,
            &format!("Merge branch '{name}' into develop"),
        )?;
        Ok(())
    }

    /// Chooses the live refs and writes them, the tags and `done`.
    fn finish(&mut self) -> std::io::Result<()> {
        if self.mark == 0 {
            writeln!(self.out, "done")?;
            return Ok(());
        }
        let mut live: Vec<(String, u32)> = Vec::new();
        let mut merged: Vec<usize> = Vec::new();
        for (i, b) in self.branches.iter().enumerate() {
            if b.head == 0 {
                continue;
            }
            match b.state {
                State::Merged => merged.push(i),
                _ => live.push((b.name.clone(), b.head)),
            }
        }
        // A feature that never got a commit still points at its base: it is a live branch too.
        self.stats.unmerged_branches = live.len() as u32;
        let target = self.o.branches as usize;
        let mut kept: Vec<usize> = Vec::new();
        while live.len() + kept.len() < target && !merged.is_empty() {
            let i = self.rng.below(merged.len() as u64) as usize;
            kept.push(merged.swap_remove(i));
        }
        let mut chosen: Vec<(String, u32, usize)> = live
            .iter()
            .map(|(n, h)| (n.clone(), *h, usize::MAX))
            .collect();
        for &k in &kept {
            chosen.push((self.branches[k].name.clone(), self.branches[k].head, k));
        }
        let mut stale = 0;
        while chosen.len() < target {
            stale += 1;
            let name = self.unique(format!("archive/stale-{stale}"));
            let m = self.rng.range(1, self.mark as u64) as u32;
            chosen.push((name, m, usize::MAX));
        }
        chosen.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, head, _) in &chosen {
            write!(self.out, "reset refs/heads/{name}\nfrom :{head}\n\n")?;
        }
        self.stats.branches = chosen.len() as u32;

        // Remote-tracking branches: main and develop always; about half of the others, some of
        // them a few commits behind; plus some remote-only branches.
        let mut remotes: Vec<(String, u32)> = Vec::new();
        for (name, head, idx) in &chosen {
            let always = name == "main" || name == "develop";
            if !always && !self.rng.chance(0.55) {
                continue;
            }
            let mut at = *head;
            if !always && *idx != usize::MAX && self.rng.chance(0.3) {
                let back = self.branches[*idx].prev[self.rng.below(3) as usize];
                if back != 0 {
                    at = back;
                }
            }
            remotes.push((name.clone(), at));
        }
        let remote_only = (target / 10).min(merged.len());
        for _ in 0..remote_only {
            let i = self.rng.below(merged.len() as u64) as usize;
            let b = merged.swap_remove(i);
            remotes.push((self.branches[b].name.clone(), self.branches[b].head));
        }
        remotes.sort();
        for (name, at) in &remotes {
            write!(self.out, "reset refs/remotes/origin/{name}\nfrom :{at}\n\n")?;
        }
        self.stats.remote_branches = remotes.len() as u32;

        let mut build = 0;
        while (self.tags.len() as u32) < self.o.tags {
            build += 1;
            let m = if self.main_history.is_empty() {
                self.rng.range(1, self.mark as u64) as u32
            } else {
                *self.rng.pick(&self.main_history)
            };
            self.tags
                .push((format!("build-{build:04}"), m, false, self.time));
        }
        let tags = std::mem::take(&mut self.tags);
        for (name, m, annotated, time) in &tags {
            if *annotated {
                let msg = format!("Release {name}\n");
                write!(
                    self.out,
                    "tag {name}\nfrom :{m}\ntagger {} <{}> {time} +0000\ndata {}\n{msg}\n",
                    AUTHORS[1].0,
                    AUTHORS[1].1,
                    msg.len()
                )?;
            } else {
                write!(self.out, "reset refs/tags/{name}\nfrom :{m}\n\n")?;
            }
        }
        self.stats.tags = tags.len() as u32;
        writeln!(self.out, "done")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(seed: u64, commits: u32, branches: u32, tags: u32) -> (Vec<u8>, GenStats) {
        let opts = GenOptions {
            commits,
            branches,
            tags,
            seed,
            ..GenOptions::default()
        };
        let mut out = Vec::new();
        let stats = write_stream(&opts, &mut out).unwrap();
        (out, stats)
    }

    #[test]
    fn stream_is_deterministic_per_seed() {
        let (a, sa) = stream(11, 3_000, 40, 8);
        let (b, sb) = stream(11, 3_000, 40, 8);
        assert_eq!(a, b);
        assert_eq!(sa, sb);
        let (c, _) = stream(12, 3_000, 40, 8);
        assert_ne!(a, c);
    }

    #[test]
    fn stream_meets_the_requested_counts() {
        for (commits, branches, tags) in [
            (3_000, 40, 8),
            (20_000, 300, 36),
            (20_000, 500, 20),
            (200, 8, 2),
        ] {
            let (s, st) = stream(5, commits, branches, tags);
            assert_eq!(st.commits, commits);
            assert_eq!(st.branches, branches);
            assert_eq!(st.tags, tags);
            let text = String::from_utf8_lossy(&s);
            assert_eq!(
                text.matches("\ncommit refs/").count() + usize::from(text.starts_with("commit ")),
                commits as usize
            );
            assert!(st.merges >= commits / 20, "{st:?}");
            assert!(st.unmerged_branches <= branches);
            assert!(st.remote_branches > 0);
            assert!(text.ends_with("done\n"));
        }
        let (_, big) = stream(5, 20_000, 400, 36);
        assert!(big.octopus >= 3, "{big:?}");
        assert!(big.roots >= 2, "{big:?}");
    }
}
