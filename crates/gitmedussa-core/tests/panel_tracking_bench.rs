//! A measurement, not a check: how long the two ahead/behind paths take on a repository the
//! caller names. Run it by hand, with nothing else running:
//!
//! ```text
//! GM_TRACKING_REPO=<folder> GM_TRACKING_BRANCH=<checked-out branch name> \
//!     cargo test -p gitmedussa-core --release --test panel_tracking_bench -- --ignored --nocapture
//! ```
mod support;

use std::time::Instant;

use gitmedussa_core::panel::{compute_tracking, TrackingPolicy, TrackingStop};
use gitmedussa_core::Git;

#[test]
#[ignore = "a measurement: needs GM_TRACKING_REPO"]
fn time_both_paths() {
    let Ok(folder) = std::env::var("GM_TRACKING_REPO") else {
        eprintln!("GM_TRACKING_REPO is not set; nothing to measure");
        return;
    };
    let branch = std::env::var("GM_TRACKING_BRANCH").ok();
    let repo = Git::start(None).unwrap().open(folder.as_ref()).unwrap();
    for (name, policy) in [
        ("all branches", TrackingPolicy::All),
        ("checked-out branch only", TrackingPolicy::CheckedOutOnly),
    ] {
        let mut times = Vec::new();
        let mut last = None;
        for _ in 0..5 {
            let start = Instant::now();
            let t = compute_tracking(&repo, branch.as_deref(), policy, &TrackingStop::new())
                .unwrap()
                .unwrap();
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            last = Some(t);
        }
        times.sort_by(|a, b| a.total_cmp(b));
        let t = last.unwrap();
        eprintln!(
            "{name}: median {:.0} ms, min {:.0} ms, max {:.0} ms ({} branches with an upstream)",
            times[2],
            times[0],
            times[4],
            t.len()
        );
    }
}
