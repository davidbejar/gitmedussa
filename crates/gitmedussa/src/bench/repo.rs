//! The scenarios that run on a repository: `first-rows` and `scroll`. Their names are the ones the
//! analysis reads for the gates (`tools/bench/analyze.py`).
//!
//! PLACEHOLDERS until the graph view can open a repository: each slot is in the table so the
//! command line, the analysis and `tools/bench/bench-mac.sh` can be prepared, and its `run` only
//! reports that the scenario is not available. While [`super::REPO_SCENARIOS_READY`] is false the
//! command-line parser refuses a repository run, so these `run` functions are not reached.
//! FOLLOW-UP: replace each `run` with the real scenario, then flip `REPO_SCENARIOS_READY`.

use super::{refuse_unavailable, RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};

/// First rows of the repository drawn, warm start. Planned result field
/// `first_rows_since_launch_ms`: the launcher's clock to the first frame that shows commit rows,
/// which is not the empty "loading" frame that `since_launch_ms` measures.
pub const FIRST_ROWS: ScenarioDef = ScenarioDef {
    name: "first-rows",
    takes_seconds: false,
    repo: RepoUse::Required,
    run,
};

/// The automated scroll over the repository for `--seconds` seconds (300 for the gate). Planned
/// result field `frame_ms`: the interval of every frame; planned memory samples `growth_start`
/// and `growth_end` taken by the script.
pub const SCROLL: ScenarioDef = ScenarioDef {
    name: "scroll",
    takes_seconds: true,
    repo: RepoUse::Required,
    run,
};

fn run(run: Run, _window: WindowHandle<MainView>, cx: &mut App) {
    refuse_unavailable(&run, cx);
}
