// A release build on Windows is a GUI program: it must not open a console window.
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::process::ExitCode;

fn main() -> ExitCode {
    // First statement: the bench modes time start-up from here.
    let t0 = std::time::Instant::now();
    gitmedussa::run(t0, std::env::args_os().skip(1))
}
