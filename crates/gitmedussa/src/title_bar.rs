//! The native title bar on Windows (decision 10 of iteration 5): dark, and coloured to match the
//! application.
//!
//! This file holds the part that does not depend on the system: which window attributes are set,
//! and the colour conversion. It builds and is tested on every platform. The call itself is in
//! the Windows-only part further down.

use gpui::Rgba;

/// A DWM window attribute this module sets. The numbers are those of `DWMWINDOWATTRIBUTE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attribute {
    /// `DWMWA_USE_IMMERSIVE_DARK_MODE`: a dark bar with light glyphs. A `BOOL`.
    ImmersiveDarkMode,
    /// `DWMWA_CAPTION_COLOR`: the colour of the bar. A `COLORREF`. Windows 11 only.
    CaptionColor,
    /// `DWMWA_TEXT_COLOR`: the colour of the title text. A `COLORREF`. Windows 11 only.
    TextColor,
}

impl Attribute {
    /// The attribute's number.
    pub const fn id(self) -> u32 {
        0
    }
}

/// One attribute and the 32-bit value to give it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    pub attribute: Attribute,
    pub value: u32,
}

/// A colour as a Win32 `COLORREF`, `0x00BBGGRR`: the alpha is dropped, and red is the low byte.
pub fn colorref(_colour: Rgba) -> u32 {
    0
}

/// The settings that make the bar dark with the given bar and text colours, in the order they are
/// applied. The dark-mode switch comes first: it works on Windows 10 and 11, and the colours,
/// which only Windows 11 knows, follow it.
pub fn settings(_caption: Rgba, _text: Rgba) -> [Setting; 3] {
    [Setting {
        attribute: Attribute::ImmersiveDarkMode,
        value: 0,
    }; 3]
}

/// The settings for the application: the bar takes the colour of the tab strip right below it,
/// and the title takes the primary text colour.
pub fn app_settings() -> [Setting; 3] {
    settings(crate::theme::background(), crate::theme::text())
}

/// Sets one attribute of the window with handle `hwnd`. Red stub.
#[cfg(windows)]
pub fn set_attribute(_hwnd: isize, _setting: Setting) -> Result<(), i32> {
    Ok(())
}
