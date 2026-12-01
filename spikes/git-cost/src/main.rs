//! git-cost: measures what it costs to drive the installed `git` for read operations.
//! Throwaway spike code. std only. See README.md.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// Windows `CREATE_NO_WINDOW`.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_NO_WINDOW_USED: bool = cfg!(windows);

const FIELDS: &str = "%H%x00%P%x00%an%x00%ae%x00%at%x00%cn%x00%ct%x00%s";

struct Ctx {
    repo: String,
}

fn git(ctx: &Ctx) -> Command {
    let mut c = Command::new("git");
    c.arg("--no-pager").arg("-C").arg(&ctx.repo);
    c.env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

fn plain_git() -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

struct Series {
    name: &'static str,
    note: String,
    values: Vec<f64>,
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p * sorted.len() as f64).ceil() as usize).max(1) - 1;
    sorted[idx.min(sorted.len() - 1)]
}

fn series_json(s: &Series) -> String {
    let mut v = s.values.clone();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    format!(
        "\"{}\":{{\"note\":{},\"count\":{},\"min_ms\":{:.3},\"p50_ms\":{:.3},\"p95_ms\":{:.3},\"p99_ms\":{:.3},\"max_ms\":{:.3}}}",
        s.name,
        jstr(&s.note),
        v.len(),
        v.first().copied().unwrap_or(0.0),
        pct(&v, 0.50),
        pct(&v, 0.95),
        pct(&v, 0.99),
        v.last().copied().unwrap_or(0.0)
    )
}

fn jstr(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Run a command to completion, reading stdout fully. Returns elapsed ms and stdout.
fn run_timed(mut c: Command) -> Result<(f64, Vec<u8>), String> {
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let t = Instant::now();
    let out = c.output().map_err(|e| format!("spawn failed: {e}"))?;
    let el = ms(t);
    if !out.status.success() {
        return Err(format!("git exited with {}", out.status));
    }
    Ok((el, out.stdout))
}

fn repeat<F: FnMut() -> Command>(n: usize, mut mk: F) -> Result<Vec<f64>, String> {
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        v.push(run_timed(mk())?.0);
    }
    Ok(v)
}

fn spread(ids: &[String], n: usize) -> Vec<String> {
    let n = n.min(ids.len());
    (0..n).map(|i| ids[i * ids.len() / n].clone()).collect()
}

fn cat_file_batch(ctx: &Ctx, ids: &[String]) -> Result<(f64, Vec<f64>), String> {
    let mut c = git(ctx);
    c.args(["cat-file", "--batch"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let t0 = Instant::now();
    let mut child: Child = c.spawn().map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut ask = |id: &str| -> Result<(), String> {
        stdin.write_all(id.as_bytes()).and_then(|_| stdin.write_all(b"\n")).and_then(|_| stdin.flush()).map_err(|e| e.to_string())?;
        let mut hdr = String::new();
        out.read_line(&mut hdr).map_err(|e| e.to_string())?;
        let size: usize = hdr
            .split_whitespace()
            .nth(2)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("bad cat-file header: {hdr:?}"))?;
        let mut body = vec![0u8; size + 1];
        out.read_exact(&mut body).map_err(|e| e.to_string())?;
        Ok(())
    };
    // Start-up: spawn until the first reply (HEAD) has been read.
    ask("HEAD")?;
    let startup = ms(t0);
    let mut v = Vec::with_capacity(ids.len());
    for id in ids {
        let t = Instant::now();
        ask(id)?;
        v.push(ms(t));
    }
    drop(stdin);
    let _ = child.wait();
    Ok((startup, v))
}

/// Streamed walk: returns (first line ms, total ms, lines).
fn walk(ctx: &Ctx, config: Option<&str>) -> Result<(f64, f64, usize), String> {
    let mut c = git(ctx);
    c.env("GIT_FLUSH", "0");
    if let Some(cfg) = config {
        c.args(["-c", cfg]);
    }
    c.args(["rev-list", "--topo-order", "--parents", "--branches", "--remotes", "--tags", "HEAD"]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let t = Instant::now();
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    let mut r = BufReader::with_capacity(64 * 1024, child.stdout.take().unwrap());
    let mut line = String::new();
    let (mut first, mut n) = (0.0, 0usize);
    loop {
        line.clear();
        if r.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            break;
        }
        if n == 0 {
            first = ms(t);
        }
        n += 1;
    }
    let st = child.wait().map_err(|e| e.to_string())?;
    let total = ms(t);
    if !st.success() {
        return Err(format!("rev-list exited with {st}"));
    }
    Ok((first, total, n))
}

fn main() {
    if let Err(e) = real_main() {
        eprintln!("git-cost: {e}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let mut repo = None;
    let mut out_path = None;
    let mut iters = 1000usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out_path = args.next(),
            "--iterations" => iters = args.next().and_then(|s| s.parse().ok()).ok_or("bad --iterations")?,
            "-h" | "--help" => {
                println!("usage: git-cost <repo> [--out <json>] [--iterations N]");
                return Ok(());
            }
            _ if repo.is_none() => repo = Some(a),
            _ => return Err(format!("unexpected argument {a}")),
        }
    }
    let ctx = Ctx { repo: repo.ok_or("usage: git-cost <repo> [--out <json>] [--iterations N]")? };
    let scale = |n: usize| (n * iters / 1000).max(1);

    let version = String::from_utf8_lossy(&run_timed({
        let mut c = plain_git();
        c.arg("--version");
        c
    })?.1)
    .trim()
    .to_string();
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);

    let mut all: Vec<Series> = Vec::new();
    let mut extra: Vec<String> = Vec::new();

    eprintln!("1 spawn cost");
    all.push(Series {
        name: "spawn_git_version",
        note: "git --version, start to exit, stdout read".into(),
        values: repeat(iters, || {
            let mut c = plain_git();
            c.arg("--version");
            c
        })?,
    });

    eprintln!("2 rev-parse HEAD");
    all.push(Series {
        name: "rev_parse_head",
        note: "git rev-parse HEAD in the repository".into(),
        values: repeat(iters, || {
            let mut c = git(&ctx);
            c.args(["rev-parse", "HEAD"]);
            c
        })?,
    });

    eprintln!("listing ids");
    let (list_ms, list) = run_timed({
        let mut c = git(&ctx);
        c.args(["rev-list", "--topo-order", "HEAD"]);
        c
    })?;
    let ids: Vec<String> = String::from_utf8_lossy(&list).lines().map(|s| s.to_string()).collect();
    if ids.is_empty() {
        return Err("repository has no commits".into());
    }
    extra.push(format!("\"commits_reachable_from_head\":{},\"rev_list_head_ms\":{:.3}", ids.len(), list_ms));
    let n200 = scale(200);
    let spread200 = spread(&ids, n200);

    eprintln!("3 git show per commit");
    all.push(Series {
        name: "show_per_commit_spawn",
        note: format!("git show -s --format=<fields>, {} commits spread across history, one process each", spread200.len()),
        values: {
            let mut v = Vec::new();
            for id in &spread200 {
                let mut c = git(&ctx);
                c.args(["show", "-s", &format!("--format={FIELDS}"), id]);
                v.push(run_timed(c)?.0);
            }
            v
        },
    });

    eprintln!("4 cat-file --batch");
    let (startup, per) = cat_file_batch(&ctx, &spread200)?;
    all.push(Series {
        name: "cat_file_batch_per_request",
        note: format!("one persistent git cat-file --batch, same {} commits, request written to reply fully read", per.len()),
        values: per,
    });
    all.push(Series {
        name: "cat_file_batch_startup",
        note: "spawn until the reply to the first request (HEAD) is read; single sample, repeated 20 times".into(),
        values: {
            let mut v = vec![startup];
            for _ in 0..19 {
                v.push(cat_file_batch(&ctx, &[])?.0);
            }
            v
        },
    });

    eprintln!("5 screenful via log --no-walk --stdin");
    let screen: Vec<String> = ids.iter().take(60).cloned().collect();
    let mut input = screen.join("\n");
    input.push('\n');
    all.push(Series {
        name: "log_no_walk_stdin_60",
        note: format!("git log --no-walk --stdin --format=<fields> with {} ids (newest commits)", screen.len()),
        values: {
            let mut v = Vec::new();
            for _ in 0..scale(50) {
                let mut c = git(&ctx);
                c.args(["log", "--no-walk=unsorted", "--stdin", &format!("--format={FIELDS}")]);
                c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
                let t = Instant::now();
                let mut ch = c.spawn().map_err(|e| e.to_string())?;
                let mut si = ch.stdin.take().unwrap();
                let data = input.clone();
                let w = std::thread::spawn(move || {
                    let _ = si.write_all(data.as_bytes());
                });
                let mut buf = Vec::new();
                ch.stdout.take().unwrap().read_to_end(&mut buf).map_err(|e| e.to_string())?;
                let _ = w.join();
                let st = ch.wait().map_err(|e| e.to_string())?;
                v.push(ms(t));
                if !st.success() || buf.is_empty() {
                    return Err("log --no-walk --stdin failed".into());
                }
            }
            v
        },
    });

    eprintln!("6 status");
    all.push(Series {
        name: "status_porcelain_v2",
        note: "git status --porcelain=v2 --branch; the synthetic repository has a tiny working tree, so this is close to the floor".into(),
        values: repeat(scale(50), || {
            let mut c = git(&ctx);
            c.args(["status", "--porcelain=v2", "--branch"]);
            c
        })?,
    });

    eprintln!("7 history walk");
    for (name, cfg, note) in [
        ("walk_with_commit_graph", None, "rev-list --topo-order --parents --branches --remotes --tags HEAD, default config"),
        ("walk_without_commit_graph", Some("core.commitGraph=false"), "same with -c core.commitGraph=false"),
    ] {
        let (mut first, mut total) = (Vec::new(), Vec::new());
        let mut lines = 0;
        for _ in 0..5 {
            let (f, t, n) = walk(&ctx, cfg)?;
            first.push(f);
            total.push(t);
            lines = n;
        }
        all.push(Series { name: Box::leak(format!("{name}_first_line").into_boxed_str()), note: format!("{note}; time to first line ({lines} lines total)"), values: first });
        all.push(Series { name: Box::leak(format!("{name}_total").into_boxed_str()), note: format!("{note}; time to end of output"), values: total });
    }

    let json = format!(
        "{{\"tool\":\"git-cost 0.1.0\",\"git_version\":{},\"os\":{},\"arch\":{},\"cpus\":{},\"repo\":{},\"iterations_arg\":{},\"create_no_window\":{},\"env_set\":{{\"GIT_OPTIONAL_LOCKS\":\"0 (all git commands)\",\"GIT_TERMINAL_PROMPT\":\"0 (all repo commands)\",\"GIT_FLUSH\":\"0 (history walks only)\"}},{},\"measurements\":{{{}}}}}",
        jstr(&version),
        jstr(std::env::consts::OS),
        jstr(std::env::consts::ARCH),
        cpus,
        jstr(&ctx.repo),
        iters,
        CREATE_NO_WINDOW_USED,
        extra.join(","),
        all.iter().map(series_json).collect::<Vec<_>>().join(",")
    );
    println!("{json}");
    if let Some(p) = out_path {
        std::fs::write(&p, &json).map_err(|e| format!("write {p}: {e}"))?;
    }
    Ok(())
}
