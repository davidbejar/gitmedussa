#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use probe_slint::AppWindow;
use slint::ComponentHandle;

fn main() {
    let app = AppWindow::new().expect("create window");
    app.run().expect("run event loop");
}
