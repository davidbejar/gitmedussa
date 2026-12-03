//! Bench modes: the product measures itself when started with `--bench <scenario>`.
//!
//! Each scenario is one module with one [`ScenarioDef`] in [`SCENARIOS`]. A later iteration adds a
//! scenario (open the 100,000-commit repository, scroll for five minutes) by adding a module and
//! one line to that table. The command-line parser and the dispatch both read the table.

mod idle;
mod report;
mod startup;

use crate::MainView;
use gpui::{App, WindowHandle};
use std::path::PathBuf;
use std::time::Instant;

/// One bench scenario.
#[derive(Debug)]
pub struct ScenarioDef {
    /// The name given to `--bench`, and written to the result as `scenario`.
    pub name: &'static str,
    /// Whether the scenario takes `--seconds`. If it does, the option is required; if it does
    /// not, the option is an error.
    pub takes_seconds: bool,
    /// Starts the scenario once the main window is open.
    pub run: fn(Run, WindowHandle<MainView>, &mut App),
}

/// Every scenario the binary knows.
pub const SCENARIOS: &[ScenarioDef] = &[startup::DEF, idle::DEF];

/// What one bench launch was asked to do, and when the process started.
#[derive(Debug)]
pub struct Run {
    /// The first statement of `main`.
    pub t0: Instant,
    pub out: PathBuf,
    pub seconds: Option<u64>,
    pub launch_epoch_ms: Option<u64>,
}
