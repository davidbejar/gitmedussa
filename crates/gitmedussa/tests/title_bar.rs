//! The native title bar's settings (decision 10 of iteration 5). The logic runs on every
//! platform. The call to Windows cannot run on this machine; its one test is Windows only.

use gitmedussa::title_bar::{app_settings, colorref, settings, Attribute, Setting};
use gpui::{rgb, rgba, Rgba};

#[test]
fn colorref_puts_red_in_the_low_byte_and_blue_in_the_high_byte() {
    assert_eq!(colorref(rgb(0xff0000)), 0x0000_00ff);
    assert_eq!(colorref(rgb(0x00ff00)), 0x0000_ff00);
    assert_eq!(colorref(rgb(0x0000ff)), 0x00ff_0000);
    assert_eq!(colorref(rgb(0x112233)), 0x0033_2211);
}

#[test]
fn colorref_drops_the_alpha() {
    assert_eq!(colorref(rgba(0x112233ff)), 0x0033_2211);
    assert_eq!(colorref(rgba(0x11223380)), 0x0033_2211);
    assert_eq!(colorref(rgba(0x11223300)), 0x0033_2211);
}

#[test]
fn colorref_keeps_black_and_white() {
    assert_eq!(colorref(rgb(0x000000)), 0);
    assert_eq!(colorref(rgb(0xffffff)), 0x00ff_ffff);
}

#[test]
fn colorref_is_exact_for_every_byte_value() {
    for byte in 0..=255u32 {
        let colour = rgb(byte | (byte << 8) | (byte << 16));
        assert_eq!(colorref(colour), byte | (byte << 8) | (byte << 16));
    }
}

#[test]
fn colorref_clamps_a_channel_out_of_range() {
    let colour = Rgba {
        r: 2.0,
        g: -1.0,
        b: 0.5,
        a: 1.0,
    };
    assert_eq!(colorref(colour), 0x0080_00ff);
}

#[test]
fn the_attributes_have_the_numbers_of_the_system() {
    assert_eq!(Attribute::ImmersiveDarkMode.id(), 20);
    assert_eq!(Attribute::CaptionColor.id(), 35);
    assert_eq!(Attribute::TextColor.id(), 36);
}

#[test]
fn settings_switch_dark_mode_on_first_then_set_the_two_colours() {
    let got = settings(rgb(0x112233), rgb(0xaabbcc));
    assert_eq!(
        got,
        [
            Setting {
                attribute: Attribute::ImmersiveDarkMode,
                value: 1
            },
            Setting {
                attribute: Attribute::CaptionColor,
                value: 0x0033_2211
            },
            Setting {
                attribute: Attribute::TextColor,
                value: 0x00cc_bbaa
            },
        ]
    );
}

#[test]
fn the_application_bar_has_the_colour_of_the_tab_strip_and_the_primary_text_colour() {
    // theme::background() is #16181d and theme::text() is #e6e8ec.
    let got = app_settings();
    assert_eq!(got[0].value, 1);
    assert_eq!(got[1].value, 0x001d_1816);
    assert_eq!(got[2].value, 0x00ec_e8e6);
}

#[cfg(windows)]
mod windows_only {
    use super::*;
    use gitmedussa::title_bar::set_attribute;

    #[test]
    fn the_attribute_numbers_match_windows_sys() {
        use windows_sys::Win32::Graphics::Dwm::{
            DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        };
        assert_eq!(
            Attribute::ImmersiveDarkMode.id(),
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32
        );
        assert_eq!(Attribute::CaptionColor.id(), DWMWA_CAPTION_COLOR as u32);
        assert_eq!(Attribute::TextColor.id(), DWMWA_TEXT_COLOR as u32);
    }

    /// No window is needed: a null handle is not a window, so the system refuses, and the
    /// refusal comes back as an error and not as a panic.
    #[test]
    fn a_handle_that_is_not_a_window_gives_an_error() {
        for setting in app_settings() {
            assert!(set_attribute(0, setting).is_err());
        }
    }
}
