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
        match self {
            Attribute::ImmersiveDarkMode => 20,
            Attribute::CaptionColor => 35,
            Attribute::TextColor => 36,
        }
    }
}

/// One attribute and the 32-bit value to give it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    pub attribute: Attribute,
    pub value: u32,
}

/// A colour as a Win32 `COLORREF`, `0x00BBGGRR`: the alpha is dropped, and red is the low byte.
pub fn colorref(colour: Rgba) -> u32 {
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u32;
    byte(colour.r) | (byte(colour.g) << 8) | (byte(colour.b) << 16)
}

/// The settings that make the bar dark with the given bar and text colours, in the order they are
/// applied. The dark-mode switch comes first: it works on Windows 10 and 11, and the colours,
/// which only Windows 11 knows, follow it.
pub fn settings(caption: Rgba, text: Rgba) -> [Setting; 3] {
    [
        Setting {
            attribute: Attribute::ImmersiveDarkMode,
            // A `BOOL`: TRUE.
            value: 1,
        },
        Setting {
            attribute: Attribute::CaptionColor,
            value: colorref(caption),
        },
        Setting {
            attribute: Attribute::TextColor,
            value: colorref(text),
        },
    ]
}

/// The settings for the application: the bar takes the colour of the tab strip right below it,
/// and the title takes the primary text colour.
pub fn app_settings() -> [Setting; 3] {
    settings(crate::theme::background(), crate::theme::text())
}

/// Sets one attribute of the window with handle `hwnd`. The error is the `HRESULT` the system
/// gave. Windows 10 refuses the two colour attributes (they need Windows 11, build 22000 or
/// later); the caller ignores that and does not look at a version number.
#[cfg(windows)]
pub fn set_attribute(hwnd: isize, setting: Setting) -> Result<(), i32> {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

    let value: u32 = setting.value;
    // SAFETY: `DwmSetWindowAttribute` checks the handle itself and answers an error for one that
    // is not a window, so a stale or null `hwnd` is not undefined behaviour. The pointer is to
    // `value`, a local that lives until the call returns, and the size passed is the size of that
    // `u32`, which is what every attribute set here takes (a `BOOL` and a `COLORREF` are both 32
    // bits). The call only reads the value.
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd as *mut c_void,
            setting.attribute.id(),
            (&value as *const u32).cast::<c_void>(),
            size_of::<u32>() as u32,
        )
    };
    if result >= 0 {
        Ok(())
    } else {
        Err(result)
    }
}

/// Makes the native bar of `window` dark and gives it the application's colours. A failure is
/// ignored, one setting at a time: on Windows 10 the colours fail and the dark switch still
/// works. Nothing is shown to the user.
#[cfg(windows)]
pub fn apply(window: &gpui::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // The full path of the trait method: `Window` also has a method of its own named
    // `window_handle`, which gives GPUI's `AnyWindowHandle` and would be called instead.
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    for setting in app_settings() {
        let _ = set_attribute(handle.hwnd.get(), setting);
    }
}

/// Applies the settings now, and again whenever the window's appearance changes. GPUI sets the
/// dark switch from the system theme at window creation and in the handler of every system theme
/// change; it tells the window's observers from a task it spawns, which runs after that handler
/// returns. So the call made here comes last and the bar stays dark when the system is light.
#[cfg(windows)]
pub fn install(window: &mut gpui::Window) {
    apply(window);
    window
        .observe_window_appearance(|window, _cx| apply(window))
        .detach();
}
