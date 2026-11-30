#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use slint::ComponentHandle;

slint::slint! {
    #[edition = "1.19"]
    export component App inherits Window {
        title: "gitMedussa smoke: Slint";
        preferred-width: 900px;
        preferred-height: 600px;
        background: #16181d;
        in property <string> toolkit-line;
        VerticalLayout {
            alignment: center;
            spacing: 12px;
            Text {
                text: "gitMedussa smoke: Slint";
                color: #e6e8ec;
                font-size: 28px;
                horizontal-alignment: center;
            }
            Text {
                text: root.toolkit-line;
                color: #e6e8ec;
                font-size: 16px;
                horizontal-alignment: center;
            }
            Text {
                text: "If you can read this, the toolkit starts here.";
                color: #35d39a;
                font-size: 16px;
                horizontal-alignment: center;
            }
        }
    }
}

fn main() {
    let app = App::new().unwrap();
    // Slint has no public API to ask which renderer was chosen. Default features on the
    // winit backend: femtovg (OpenGL) first, software renderer as fallback.
    app.set_toolkit_line(
        format!(
            "Slint {} (pinned), winit backend, renderer: femtovg (OpenGL) by default, software fallback",
            "1.19.1"
        )
        .into(),
    );
    app.run().unwrap();
}
