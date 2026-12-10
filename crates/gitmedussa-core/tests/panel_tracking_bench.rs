//! A measurement, not a check: how long the ahead/behind paths take on a repository the caller
//! names, and for the batched path how long the first counts take, and a refresh with nothing
//! moved. Run it by hand, with nothing else running:
//!
//! ```text
//! GM_TRACKING_REPO=<folder> GM_TRACKING_BRANCH=<checked-out branch name> \
//!     cargo test -p gitmedussa-core --release --test panel_tracking_bench -- --ignored --nocapture
//! ```
mod support;

use std::time::Instant;

use std::sync::Mutex;
use std::time::Duration;

use gitmedussa_core::panel::{
    compute_tracking, compute_tracking_in, Tracking, TrackingPolicy, TrackingSession, TrackingStop,
};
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
    let batched = |session: &TrackingSession| {
        // The listing's report, then one per batch.
        let reports: Mutex<Vec<Duration>> = Mutex::new(Vec::new());
        let start = Instant::now();
        let progress = |_: &Tracking| reports.lock().unwrap().push(start.elapsed());
        let t = compute_tracking_in(
            &repo,
            branch.as_deref(),
            TrackingPolicy::DEFAULT,
            session,
            &TrackingStop::new(),
            &progress,
        )
        .unwrap()
        .unwrap();
        let all = start.elapsed();
        (reports.into_inner().unwrap(), all, t)
    };
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    for _ in 0..5 {
        let session = TrackingSession::new();
        let (reports, all, t) = batched(&session);
        let (_, again, _) = batched(&session);
        eprintln!(
            "batched: listing {:.0} ms, first batch {:.0} ms, all counted {:.0} ms ({:?}), \
             {} batches, {} processes at most, {} pairs kept; again with nothing moved {:.0} ms",
            reports.first().copied().map(ms).unwrap_or(f64::NAN),
            reports.get(1).copied().map(ms).unwrap_or(f64::NAN),
            ms(all),
            t.mode(),
            reports.len().saturating_sub(1),
            session.most_processes(),
            session.cached_pairs(),
            ms(again),
        );
    }
}
