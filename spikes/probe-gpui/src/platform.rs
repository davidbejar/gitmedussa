//! Small platform-specific touches.

use gpui::{App, WindowHandle};

/// Windows: asks DWM for a dark title bar (DWMWA_USE_IMMERSIVE_DARK_MODE = 20), whatever the system
/// theme. GPUI itself only sets this from the system appearance, so on a light Windows the title bar
/// would stay light. GPUI resets it if the system appearance changes while the probe runs.
/// No effect elsewhere (macOS follows the system appearance; the probe does not force it).
pub fn dark_title_bar<V: 'static>(handle: &WindowHandle<V>, cx: &mut App) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: isize,
                attribute: u32,
                value: *const core::ffi::c_void,
                size: u32,
            ) -> i32;
        }
        handle
            .update(cx, |_, window, _| {
                if let Ok(h) = HasWindowHandle::window_handle(window) {
                    if let RawWindowHandle::Win32(w) = h.as_raw() {
                        let dark: i32 = 1;
                        // SAFETY: a valid HWND from GPUI, and a BOOL-sized value for attribute 20.
                        unsafe {
                            DwmSetWindowAttribute(
                                w.hwnd.get(),
                                20,
                                &dark as *const i32 as *const _,
                                4,
                            );
                        }
                    }
                }
            })
            .ok();
    }
    #[cfg(not(windows))]
    {
        let _ = (handle, cx);
    }
}
