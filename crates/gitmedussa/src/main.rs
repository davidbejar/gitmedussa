// A release build on Windows is a GUI program: it must not open a console window.
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

fn main() {
    gitmedussa::run();
}
