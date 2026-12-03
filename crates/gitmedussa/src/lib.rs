//! The gitMedussa application: window setup and views. The binary in `main.rs` only calls [`run`].

mod main_window;
mod theme;

pub use main_window::{
    main_window_options, open_main_window, open_main_window_with_hook, MainView,
};
