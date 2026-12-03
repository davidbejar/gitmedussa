//! Scenario `idle`: open the window, then draw nothing for a number of seconds.

use super::{Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "idle",
    takes_seconds: true,
    run,
};

fn run(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App) {
    todo!("idle scenario")
}
