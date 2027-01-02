//! The window's size in the settings (DES-0146): the key, what counts as a usable size, and the
//! arithmetic that fits a saved size to a screen.

use gitmedussa_core::settings::{LayoutSettings, Settings};

const HEADER: &str = "gitmedussa-settings 1\n";

fn with_size(size: (f32, f32)) -> Settings {
    let mut settings = Settings::new();
    settings.view.layout.set_window_size(Some(size));
    settings
}

#[test]
fn the_size_is_written_as_one_key_and_read_back() {
    let settings = with_size((1440., 900.));
    let text = settings.to_text();
    assert!(text.contains("\nwindow.size = 1440x900\n"), "{text}");
    let parsed = Settings::parse(text.as_bytes());
    assert_eq!(
        parsed.settings.view.layout.window_size(),
        Some((1440., 900.))
    );
    assert_eq!((parsed.malformed_lines, parsed.unknown_lines), (0, 0));
    assert_eq!(parsed.settings.to_text(), text);
}

#[test]
fn without_a_saved_size_there_is_no_line() {
    let text = Settings::new().to_text();
    assert!(!text.contains("window."), "{text}");
    let parsed = Settings::parse(HEADER.as_bytes());
    assert_eq!(parsed.settings.view.layout.window_size(), None);
}

#[test]
fn a_size_that_makes_no_sense_is_read_as_not_saved() {
    for value in [
        "0x0",
        "0x900",
        "1440x0",
        "-1440x900",
        "NaNx900",
        "1440xNaN",
        "infx900",
        "999x900",
        "1440x599",
        "99999x900",
        "1440",
        "1440x",
        "x900",
        "1440x900x1",
        "wide",
        "",
    ] {
        let parsed = Settings::parse(format!("{HEADER}window.size = {value}\n").as_bytes());
        assert_eq!(parsed.settings.view.layout.window_size(), None, "{value:?}");
        assert_eq!(parsed.malformed_lines, 1, "{value:?}");
    }
}

#[test]
fn the_smallest_window_is_a_usable_size() {
    let min = LayoutSettings::MIN_WINDOW;
    assert_eq!(min, (1000., 600.));
    assert_eq!(with_size(min).view.layout.window_size(), Some(min));
}

#[test]
fn a_size_set_by_the_program_that_is_not_usable_is_not_kept() {
    for bad in [
        (0., 0.),
        (-1., 700.),
        (f32::NAN, 700.),
        (1200., f32::INFINITY),
        (999., 700.),
        (1200., 599.),
        (20_000., 700.),
    ] {
        let mut settings = with_size((1200., 700.));
        settings.view.layout.set_window_size(Some(bad));
        assert_eq!(settings.view.layout.window_size(), None, "{bad:?}");
    }
}

#[test]
fn a_size_larger_than_the_screen_is_cut_to_it_and_never_below_the_minimum() {
    let fit = LayoutSettings::fit_window;
    assert_eq!(fit((1200., 700.), (1920., 1055.)), (1200., 700.));
    assert_eq!(fit((2500., 1300.), (1920., 1055.)), (1920., 1055.));
    assert_eq!(fit((2500., 700.), (1920., 1055.)), (1920., 700.));
    assert_eq!(fit((1200., 1300.), (1920., 1055.)), (1200., 1055.));
    // A screen smaller than the smallest window.
    assert_eq!(fit((1200., 700.), (800., 500.)), (1000., 600.));
    // A screen that says nothing sensible changes nothing.
    for area in [(0., 0.), (-5., -5.), (f32::NAN, f32::NAN)] {
        assert_eq!(fit((1200., 700.), area), (1200., 700.), "{area:?}");
    }
}

#[test]
fn a_window_is_moved_into_the_screen_only_as_far_as_it_has_to() {
    let place = LayoutSettings::place_window;
    // It fits where it is: it stays.
    assert_eq!(place(100., 500., 0., 1000.), 100.);
    // Above the area (a menu bar), or past its end (a task bar).
    assert_eq!(place(10., 500., 25., 1000.), 25.);
    assert_eq!(place(600., 500., 0., 1000.), 500.);
    // Longer than the area: at its start.
    assert_eq!(place(-50., 1200., 25., 1000.), 25.);
}
