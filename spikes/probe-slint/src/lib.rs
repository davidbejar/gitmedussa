//! gitMedussa UI toolkit probe, Slint candidate. Throwaway spike code: see NOTES.md.
//!
//! The UI and its controller live in this library so the integration test in `tests/` can build
//! the same window on Slint's headless testing backend. Backend and renderer selection and every
//! winit-only hook stay in `main.rs`.

slint::include_modules!();
