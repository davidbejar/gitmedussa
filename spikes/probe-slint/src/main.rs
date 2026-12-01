#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use std::path::PathBuf;

use probe_core::snapshot::Snapshot;
use probe_slint::Probe;
use slint::ComponentHandle;

struct Args {
    snapshot: PathBuf,
    diff: Option<PathBuf>,
    bench: Option<String>,
    out: Option<PathBuf>,
    seconds: Option<f64>,
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut snapshot = None;
    let mut diff = None;
    let mut bench = None;
    let mut out = None;
    let mut seconds = None;
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--snapshot" => snapshot = Some(PathBuf::from(val()?)),
            "--diff" => diff = Some(PathBuf::from(val()?)),
            "--bench" => bench = Some(val()?),
            "--out" => out = Some(PathBuf::from(val()?)),
            "--seconds" => seconds = Some(val()?.parse::<f64>().map_err(|e| e.to_string())?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(Args {
        snapshot: snapshot.ok_or("--snapshot <file> is required")?,
        diff,
        bench,
        out,
        seconds,
    })
}

fn main() {
    let _start = std::time::Instant::now();
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("probe-slint: {e}\nusage: probe-slint --snapshot <file> --diff <file> [--bench <scenario>] [--out <json>] [--seconds N]");
            std::process::exit(2);
        }
    };
    let _ = (&args.diff, &args.bench, &args.out, &args.seconds);
    let snap = Snapshot::load(&args.snapshot)
        .unwrap_or_else(|e| panic!("load {}: {e}", args.snapshot.display()))
        .into_static();
    let probe = Probe::new(snap).expect("create window");
    probe.app.run().expect("run event loop");
}
