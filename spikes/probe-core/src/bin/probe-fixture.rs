//! `probe-fixture`: generate fixtures, build snapshots, inspect them and benchmark the data path.
//!
//! Run without arguments for usage.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use probe_core::diff::{generate_diff, Diff, DEFAULT_DIFF_LINES};
use probe_core::generate::{generate_repo, GenOptions};
use probe_core::layout::{EdgeKind, WindowBuf, DEFAULT_CHECKPOINT_INTERVAL};
use probe_core::loader::{load_snapshot, LoadStats, WalkOptions, WalkOrder};
use probe_core::rng::Rng;
use probe_core::rows::{DateStyle, Row, RowOptions, Rows};
use probe_core::snapshot::{ChipKind, Snapshot};

const USAGE: &str = "usage:
  probe-fixture gen-repo <dir> [--commits N] [--branches N] [--tags N] [--seed S] [--no-commit-graph]
  probe-fixture snapshot <repo> -o <file> [--date-order] [--interval N] [--config name=value]...
  probe-fixture inspect <file> [--rows A..B] [--absolute] [--max-lanes N]
  probe-fixture gen-diff -o <file> [--seed S] [--lines N]
  probe-fixture bench <repo> [--date-order] [--interval N] [--config name=value]...";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("gen-repo") => gen_repo(&args[1..]),
        Some("snapshot") => snapshot(&args[1..]),
        Some("inspect") => inspect(&args[1..]),
        Some("gen-diff") => gen_diff(&args[1..]),
        Some("bench") => bench(&args[1..]),
        _ => Err(String::new()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("probe-fixture: {e}");
            }
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Minimal argument reader: positionals, `--flag`, `--key value` (and `-o value`).
struct Args {
    positional: Vec<String>,
    named: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(args: &[String], with_value: &[&str]) -> Result<Args, String> {
        let mut a = Args {
            positional: Vec::new(),
            named: Vec::new(),
        };
        let mut it = args.iter();
        while let Some(x) = it.next() {
            if x.starts_with('-') {
                if with_value.contains(&x.as_str()) {
                    let v = it.next().ok_or_else(|| format!("{x} needs a value"))?;
                    a.named.push((x.clone(), Some(v.clone())));
                } else {
                    a.named.push((x.clone(), None));
                }
            } else {
                a.positional.push(x.clone());
            }
        }
        Ok(a)
    }

    fn check(&self, allowed: &[&str], positionals: usize) -> Result<(), String> {
        if let Some((k, _)) = self
            .named
            .iter()
            .find(|(k, _)| !allowed.contains(&k.as_str()))
        {
            return Err(format!("unknown option {k}"));
        }
        if self.positional.len() != positionals {
            return Err(format!("expected {positionals} positional argument(s)"));
        }
        Ok(())
    }

    fn flag(&self, k: &str) -> bool {
        self.named.iter().any(|(n, _)| n == k)
    }

    fn value(&self, k: &str) -> Option<&str> {
        self.named
            .iter()
            .rev()
            .find(|(n, _)| n == k)
            .and_then(|(_, v)| v.as_deref())
    }

    fn values(&self, k: &str) -> Vec<String> {
        self.named
            .iter()
            .filter(|(n, _)| n == k)
            .filter_map(|(_, v)| v.clone())
            .collect()
    }

    fn num<T: std::str::FromStr>(&self, k: &str, default: T) -> Result<T, String> {
        match self.value(k) {
            Some(v) => v.parse().map_err(|_| format!("{k}: not a number: {v}")),
            None => Ok(default),
        }
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn gen_repo(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["--commits", "--branches", "--tags", "--seed"])?;
    a.check(
        &[
            "--commits",
            "--branches",
            "--tags",
            "--seed",
            "--no-commit-graph",
        ],
        1,
    )?;
    let d = GenOptions::default();
    let opts = GenOptions {
        commits: a.num("--commits", d.commits)?,
        branches: a.num("--branches", d.branches)?,
        tags: a.num("--tags", d.tags)?,
        seed: a.num("--seed", d.seed)?,
        commit_graph: !a.flag("--no-commit-graph"),
        ..d
    };
    if !(300..=500).contains(&opts.branches) {
        eprintln!(
            "note: {} branches is outside the 300 to 500 design range",
            opts.branches
        );
    }
    let dir = PathBuf::from(&a.positional[0]);
    let r = generate_repo(&dir, &opts).map_err(|e| e.to_string())?;
    let s = r.stats;
    println!("repository: {}", dir.display());
    println!("seed: {}", opts.seed);
    println!("commits: {}", s.commits);
    println!("merges: {} (octopus: {})", s.merges, s.octopus);
    println!("roots: {}", s.roots);
    println!(
        "local branches: {} (never merged: {})",
        s.branches, s.unmerged_branches
    );
    println!("remote branches: {}", s.remote_branches);
    println!("tags: {}", s.tags);
    println!("import time: {:.0} ms", ms(r.import));
    match r.commit_graph {
        Some(t) => println!("commit-graph write: {:.0} ms", ms(t)),
        None => println!("commit-graph write: skipped"),
    }
    println!("total time: {:.0} ms", ms(r.total));
    Ok(())
}

fn walk_options(a: &Args) -> WalkOptions {
    WalkOptions {
        order: if a.flag("--date-order") {
            WalkOrder::Date
        } else {
            WalkOrder::Topo
        },
        config: a.values("--config"),
        ..WalkOptions::default()
    }
}

fn has_commit_graph(repo: &Path) -> bool {
    [
        repo.join(".git").join("objects").join("info"),
        repo.join("objects").join("info"),
    ]
    .iter()
    .any(|info| info.join("commit-graph").exists() || info.join("commit-graphs").exists())
}

fn snapshot(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["-o", "--interval", "--config"])?;
    a.check(&["-o", "--date-order", "--interval", "--config"], 1)?;
    let out = a.value("-o").ok_or("snapshot needs -o <file>")?;
    let repo = PathBuf::from(&a.positional[0]);
    let opts = walk_options(&a);
    let interval = a.num("--interval", DEFAULT_CHECKPOINT_INTERVAL)?;
    let (snap, stats) = load_snapshot(&repo, &opts, interval).map_err(|e| e.to_string())?;
    let t = Instant::now();
    snap.save(out)
        .map_err(|e| format!("cannot write {out}: {e}"))?;
    let save = t.elapsed();
    let size = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
    let n = snap.row_count().max(1) as f64;
    println!(
        "repository: {} (commit-graph file: {})",
        repo.display(),
        if has_commit_graph(&repo) { "yes" } else { "no" }
    );
    println!(
        "order: {}",
        if opts.order == WalkOrder::Date {
            "date"
        } else {
            "topo"
        }
    );
    println!("commits: {}", snap.row_count());
    println!("ref chips: {}", snap.chip_count());
    println!("authors: {}", snap.author_count());
    print_load(&stats);
    println!(
        "lane width: max {} lanes, mean {:.1}",
        snap.lane_width(),
        snap.layout().mean_width()
    );
    println!(
        "bytes per commit in memory: {:.1} without text, {:.1} with text",
        snap.heap_bytes_without_text() as f64 / n,
        snap.heap_bytes() as f64 / n
    );
    println!(
        "snapshot file size: {size} bytes ({:.1} bytes per commit), written in {:.1} ms",
        size as f64 / n,
        ms(save)
    );
    println!("snapshot: {out}");
    Ok(())
}

fn print_load(s: &LoadStats) {
    match s.first_record {
        Some(t) => println!("time to first row: {:.1} ms", ms(t)),
        None => println!("time to first row: (no commits)"),
    }
    println!("total walk: {:.1} ms", ms(s.walk));
    println!(
        "build (resolve parents, chips, layout): {:.1} ms",
        ms(s.build)
    );
    println!("layout: {:.1} ms", ms(s.layout));
}

fn parse_range(s: &str) -> Result<std::ops::Range<u32>, String> {
    let (a, b) = s
        .split_once("..")
        .ok_or_else(|| format!("bad range {s}, expected A..B"))?;
    let a: u32 = a.parse().map_err(|_| format!("bad range {s}"))?;
    let b: u32 = b.parse().map_err(|_| format!("bad range {s}"))?;
    Ok(a..b)
}

/// ASCII drawing of one row's lanes: two characters per lane.
fn ascii_graph(row: &Row<'_>, lanes: usize) -> String {
    let mut cells = vec![b' '; lanes * 2];
    let put = |col: usize, c: u8, prio: u8, cells: &mut Vec<u8>| {
        if col < cells.len() {
            let current = match cells[col] {
                b' ' => 0,
                b'-' => 1,
                b'|' => 2,
                b'/' | b'\\' => 3,
                _ => 4,
            };
            if prio >= current {
                cells[col] = c;
            }
        }
    };
    let node = row.node_lane as usize;
    for e in row.edges {
        let l = e.lane as usize;
        match e.kind {
            EdgeKind::Vertical | EdgeKind::TopToNode | EdgeKind::NodeToBottom => {
                put(l * 2, b'|', 2, &mut cells)
            }
            EdgeKind::CurveIn | EdgeKind::CurveOut => {
                let (lo, hi) = (l.min(node), l.max(node));
                for c in lo * 2 + 1..hi * 2 {
                    put(c, b'-', 1, &mut cells);
                }
                let up_right = (e.kind == EdgeKind::CurveIn) == (l > node);
                put(l * 2, if up_right { b'/' } else { b'\\' }, 3, &mut cells);
            }
        }
    }
    put(
        node * 2,
        if row.is_merge { b'M' } else { b'*' },
        4,
        &mut cells,
    );
    let mut s = String::from_utf8(cells).unwrap();
    if node >= lanes {
        // The node is beyond the drawn lanes: say where it is.
        s.push_str(&format!(" >{}{node}", if row.is_merge { 'M' } else { '*' }));
    }
    s
}

fn chip_text(row: &Row<'_>) -> String {
    let mut s = String::new();
    for c in row.refs {
        let mark = match c.kind {
            ChipKind::Head => "HEAD".to_string(),
            ChipKind::Branch => format!(
                "{}{}{}",
                if c.is_head { "*" } else { "" },
                c.name,
                if c.on_remote { " (+origin)" } else { "" }
            ),
            ChipKind::Remote => c.name.to_string(),
            ChipKind::Tag => format!("tag: {}", c.name),
        };
        s.push('[');
        s.push_str(&mark);
        s.push_str("] ");
    }
    s
}

fn inspect(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["--rows", "--max-lanes"])?;
    a.check(&["--rows", "--absolute", "--max-lanes"], 1)?;
    let snap = Snapshot::load(&a.positional[0]).map_err(|e| e.to_string())?;
    let range = match a.value("--rows") {
        Some(r) => parse_range(r)?,
        None => 0..40,
    };
    let max_lanes: usize = a.num("--max-lanes", 40)?;
    let opts = RowOptions {
        date_style: if a.flag("--absolute") {
            DateStyle::Absolute
        } else {
            DateStyle::Relative
        },
        now: None,
    };
    let rows = snap.rows(range, &opts);
    let lanes = (rows.max_width() as usize).min(max_lanes);
    println!(
        "{} commits, lane width {} (mean {:.1}); rows {:?}, {} lanes wide here{}",
        snap.row_count(),
        snap.lane_width(),
        snap.layout().mean_width(),
        rows.range(),
        rows.max_width(),
        if (rows.max_width() as usize) > max_lanes {
            format!(", drawing the first {max_lanes}")
        } else {
            String::new()
        }
    );
    for r in rows.iter() {
        println!(
            "{:>7} {} {} {:>14}  {:<20} {}{}",
            r.index,
            ascii_graph(&r, lanes),
            r.short_sha,
            r.date,
            truncate(r.author_name, 20),
            chip_text(&r),
            r.subject
        );
    }
    Ok(())
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    }
}

fn gen_diff(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["-o", "--seed", "--lines"])?;
    a.check(&["-o", "--seed", "--lines"], 0)?;
    let out = a.value("-o").ok_or("gen-diff needs -o <file>")?;
    let text = generate_diff(a.num("--seed", 1)?, a.num("--lines", DEFAULT_DIFF_LINES)?);
    std::fs::write(out, &text).map_err(|e| format!("cannot write {out}: {e}"))?;
    let d = Diff::parse(text).map_err(|e| e.to_string())?;
    let longest = (0..d.len())
        .map(|i| d.line_text(i).len())
        .max()
        .unwrap_or(0);
    println!("diff: {out}");
    println!(
        "lines: {}, files: {}, bytes: {}, longest line: {longest} bytes",
        d.len(),
        d.files().len(),
        d.text().len()
    );
    Ok(())
}

/// Statistics of a sample of durations, in microseconds.
fn summary(mut v: Vec<f64>) -> (f64, f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    (v[0], at(0.5), at(0.95), v[v.len() - 1])
}

fn bench(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["--interval", "--config"])?;
    a.check(&["--date-order", "--interval", "--config"], 1)?;
    let repo = PathBuf::from(&a.positional[0]);
    let opts = walk_options(&a);
    let interval = a.num("--interval", DEFAULT_CHECKPOINT_INTERVAL)?;
    let git_version = std::process::Command::new("git")
        .arg("--version")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let (built, stats) = load_snapshot(&repo, &opts, interval).map_err(|e| e.to_string())?;
    let file =
        std::env::temp_dir().join(format!("probe-fixture-bench-{}.snap", std::process::id()));
    let t = Instant::now();
    built.save(&file).map_err(|e| e.to_string())?;
    let save = t.elapsed();
    let file_bytes = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    drop(built);

    let mut loads = Vec::new();
    let mut snap = None;
    for _ in 0..7 {
        let t = Instant::now();
        let s = Snapshot::load(&file).map_err(|e| e.to_string())?;
        loads.push(ms(t.elapsed()));
        snap = Some(s);
    }
    let _ = std::fs::remove_file(&file);
    let snap = snap.unwrap();
    let n = snap.row_count();

    // rows() for 60 rows at many starts: random, just after a checkpoint, just before one (the
    // longest replay), and around the widest row.
    let mut starts: Vec<u32> = Vec::new();
    let mut rng = Rng::new(42);
    let last = n.saturating_sub(60);
    for _ in 0..1000 {
        starts.push(rng.below(last as u64 + 1) as u32);
    }
    let mut k = interval;
    while k < last {
        starts.push(k);
        starts.push(k - 1);
        k += interval;
    }
    // Row widths are not stored; find the widest row by laying out the graph in chunks.
    let mut buf = WindowBuf::default();
    let (mut widest, mut widest_w) = (0u32, 0u16);
    let mut c = 0;
    while c < n {
        snap.layout()
            .window_into(snap.graph(), c..(c + 4096).min(n), &mut buf);
        for (i, r) in buf.rows.iter().enumerate() {
            if r.width > widest_w {
                (widest, widest_w) = (c + i as u32, r.width);
            }
        }
        c += 4096;
    }
    drop(buf);
    for _ in 0..20 {
        starts.push(widest.saturating_sub(30).min(last));
    }
    let ro = RowOptions::default();
    let mut rows = Rows::new(&snap);
    let mut reused = Vec::with_capacity(starts.len());
    for &s in &starts {
        let t = Instant::now();
        rows.fill(s..s + 60, &ro);
        reused.push(t.elapsed().as_secs_f64() * 1e6);
        std::hint::black_box(rows.len());
    }
    let mut fresh = Vec::with_capacity(200);
    for &s in starts.iter().take(200) {
        let t = Instant::now();
        let r = snap.rows(s..s + 60, &ro);
        fresh.push(t.elapsed().as_secs_f64() * 1e6);
        std::hint::black_box(r.len());
    }
    let mut boundary = Vec::new();
    for &s in starts.iter().filter(|&&s| s % interval == interval - 1) {
        let t = Instant::now();
        rows.fill(s..s + 60, &ro);
        boundary.push(t.elapsed().as_secs_f64() * 1e6);
    }
    let (rmin, rmed, rp95, rmax) = summary(reused);
    let (_, fmed, _, _) = summary(fresh);
    let bmed = if boundary.is_empty() {
        0.0
    } else {
        summary(boundary).1
    };
    let probe = snap.sha_hex(n.saturating_sub(1).min(n / 2));
    let t = Instant::now();
    let found = snap.find_by_sha_prefix(&probe[..7]);
    let find_us = t.elapsed().as_secs_f64() * 1e6;
    std::hint::black_box(found);
    let (lmin, lmed, _, _) = summary(loads);

    let nn = n.max(1) as f64;
    let mut j = String::from("{");
    let mut field = |k: &str, v: String| {
        if j.len() > 1 {
            j.push(',');
        }
        j.push_str(&format!("\"{k}\":{v}"));
    };
    let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    field("git", q(&git_version));
    field(
        "os",
        q(&format!(
            "{}-{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )),
    );
    field(
        "order",
        q(if opts.order == WalkOrder::Date {
            "date"
        } else {
            "topo"
        }),
    );
    field("commit_graph_file", has_commit_graph(&repo).to_string());
    field("config", q(&opts.config.join(" ")));
    field("commits", n.to_string());
    field("ref_chips", snap.chip_count().to_string());
    field("authors", snap.author_count().to_string());
    field(
        "first_row_ms",
        format!("{:.2}", stats.first_record.map(ms).unwrap_or(0.0)),
    );
    field("walk_ms", format!("{:.1}", ms(stats.walk)));
    field("build_ms", format!("{:.1}", ms(stats.build)));
    field("layout_ms", format!("{:.2}", ms(stats.layout)));
    field(
        "bytes_per_commit_no_text",
        format!("{:.1}", snap.heap_bytes_without_text() as f64 / nn),
    );
    field(
        "bytes_per_commit_with_text",
        format!("{:.1}", snap.heap_bytes() as f64 / nn),
    );
    field("snapshot_heap_bytes", snap.heap_bytes().to_string());
    field("snapshot_file_bytes", file_bytes.to_string());
    field("save_ms", format!("{:.2}", ms(save)));
    field("load_ms", format!("{:.2}", lmed));
    field("load_min_ms", format!("{:.2}", lmin));
    field("max_lanes", snap.lane_width().to_string());
    field("widest_row", widest.to_string());
    field("mean_lanes", format!("{:.1}", snap.layout().mean_width()));
    field("checkpoint_interval", interval.to_string());
    field("rows60_calls", starts.len().to_string());
    field("rows60_min_us", format!("{rmin:.1}"));
    field("rows60_median_us", format!("{rmed:.1}"));
    field("rows60_p95_us", format!("{rp95:.1}"));
    field("rows60_max_us", format!("{rmax:.1}"));
    field("rows60_before_checkpoint_median_us", format!("{bmed:.1}"));
    field("rows60_fresh_alloc_median_us", format!("{fmed:.1}"));
    field("find_sha_prefix_us", format!("{find_us:.1}"));
    field(
        "peak_rss_bytes",
        peak_rss()
            .map(|b| b.to_string())
            .unwrap_or_else(|| "null".into()),
    );
    j.push('}');
    println!("{j}");
    Ok(())
}

/// Peak resident memory of this process, where the platform makes it cheap to ask.
#[cfg(target_os = "macos")]
fn peak_rss() -> Option<u64> {
    extern "C" {
        fn getrusage(who: i32, usage: *mut i64) -> i32;
    }
    // struct rusage: two struct timeval (16 bytes each), then ru_maxrss (bytes on macOS).
    let mut buf = [0i64; 18];
    // SAFETY: buf is larger than struct rusage (144 bytes) and suitably aligned.
    let rc = unsafe { getrusage(0, buf.as_mut_ptr()) };
    (rc == 0).then_some(buf[4] as u64)
}

#[cfg(windows)]
fn peak_rss() -> Option<u64> {
    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(
            process: isize,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }
    let mut c: ProcessMemoryCounters = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    // SAFETY: c is a correctly sized PROCESS_MEMORY_COUNTERS and cb says so.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (ok != 0).then_some(c.peak_working_set_size as u64)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn peak_rss() -> Option<u64> {
    None
}
