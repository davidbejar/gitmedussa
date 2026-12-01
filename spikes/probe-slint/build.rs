fn main() {
    // Pin the widget style to a dark one, so the std-widgets (LineEdit, ListView scroll bars,
    // the Slint-rendered menu fallback) look the same on macOS and Windows and do not follow
    // the OS light/dark setting.
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint UI failed to compile");
}
