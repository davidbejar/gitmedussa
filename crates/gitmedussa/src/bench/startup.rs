//! Scenario `startup`: time from the first statement of `main` to the first presented frame.

use super::{Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "startup",
    takes_seconds: false,
    run,
};

fn run(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App) {
    todo!("startup scenario")
}
