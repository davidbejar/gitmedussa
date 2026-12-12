//! Scenario `history`: the file history screen and the blame, timed. Recorded, never gated.
//! (Stub: the run is written test-first, see the commits that follow.)

use super::{RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "history",
    takes_seconds: true,
    repo: RepoUse::File,
    run: run_history,
};

fn run_history(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App) {}
