//! The frame of the main window: what the system puts around the content.
//!
//! The application's sizes are those of the content (1280 by 800, the benchmark's pinned size).
//! GPUI takes `WindowOptions::window_bounds` as the window's visible frame, native title bar
//! included. So the program entry asks the system, before the window exists, how much its frame
//! adds, and gives GPUI the frame that leaves the content its size. The window then opens at its
//! final size: a resize after the open would show, and draw, a frame of the wrong size first.
//!
//! The arithmetic builds and is tested on every platform. The questions to the system are in the
//! two platform parts further down.

use gpui::{Bounds, Pixels, Point, Size, WindowBounds, WindowOptions, point, px};

/// How the visible frame of a window differs from the bounds asked for its content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Surround {
    /// How much larger than the content the frame is.
    grow: Size<Pixels>,
    /// How far from the place asked for the content the frame's top left corner is put.
    shift: Point<Pixels>,
}

/// Makes the window's bounds in `options` those of the frame around a content of that size, and
/// gives that size: `None` when they name none. When the system does not answer, the bounds stay
/// as they are and the content will come out smaller.
pub fn make_room(options: &mut WindowOptions) -> Option<Size<Pixels>> {
    let surround = system_surround(options).unwrap_or_default();
    surround_content(options, surround)
}

fn surround_content(options: &mut WindowOptions, surround: Surround) -> Option<Size<Pixels>> {
    let Some(WindowBounds::Windowed(bounds)) = &mut options.window_bounds else {
        return None;
    };
    let content = bounds.size;
    *bounds = Bounds::new(
        bounds.origin + surround.shift,
        Size {
            width: content.width + surround.grow.width,
            height: content.height + surround.grow.height,
        },
    );
    Some(content)
}

/// Whether a window's content came out at another size than the one asked for. The two are compared
/// in device pixels: at some custom scales (106 dpi) no window is exactly 1280 points wide.
pub fn content_is_off(seen: Size<Pixels>, asked: Size<Pixels>, scale: f32) -> bool {
    seen.to_device_pixels(scale) != asked.to_device_pixels(scale)
}

/// The surround on macOS: a title bar of `title_bar` points on top and nothing at the sides. The
/// frame's corner is the place asked for, which is where the application's windows always opened.
#[cfg(any(target_os = "macos", test))]
fn macos_surround(title_bar: f64) -> Surround {
    Surround {
        grow: Size {
            width: px(0.),
            height: px(title_bar as f32),
        },
        shift: point(px(0.), px(0.)),
    }
}

/// What `AdjustWindowRectExForDpi` adds to an empty client area, in device pixels. The sides and
/// the bottom include the invisible borders that only take the mouse.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug)]
struct NativeBorders {
    title_bar: i32,
    bottom: i32,
}

/// The surround on Windows: the title bar on top, and the thin visible border (`visible` device
/// pixels) at the sides and the bottom. The whole window, invisible borders included, has the
/// middle of the content asked for in its middle, as it had when GPUI took the content's bounds.
#[cfg(any(windows, test))]
fn windows_surround(native: NativeBorders, visible: i32, dpi: u32) -> Surround {
    let points = |device: i32| px(device as f32 * 96. / dpi as f32);
    Surround {
        grow: Size {
            width: points(2 * visible),
            height: points(native.title_bar + visible),
        },
        shift: point(
            points(-visible),
            points(-((native.title_bar + native.bottom) / 2)),
        ),
    }
}

/// The thickness of the visible border, in device pixels. Windows tells it only for a window that
/// exists (`DWMWA_VISIBLE_FRAME_BORDER_THICKNESS`): one pixel at 100 %, scaled with the display on
/// Windows 11. Windows 10 does not know the attribute, and GPUI then counts one pixel.
#[cfg(any(windows, test))]
fn visible_border(build: u32, dpi: u32) -> i32 {
    const WINDOWS_11: u32 = 22000;
    if build < WINDOWS_11 {
        return 1;
    }
    ((dpi + 48) / 96).max(1) as i32
}

#[cfg(target_os = "macos")]
fn system_surround(options: &WindowOptions) -> Option<Surround> {
    use objc2_app_kit::{NSWindow, NSWindowStyleMask};
    use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};

    // The style GPUI gives a window with a native title bar.
    let mut style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
    style.set(NSWindowStyleMask::Resizable, options.is_resizable);
    style.set(NSWindowStyleMask::Miniaturizable, options.is_minimizable);
    let content = NSRect::new(NSPoint::new(0., 0.), NSSize::new(100., 100.));
    let frame =
        NSWindow::frameRectForContentRect_styleMask(content, style, MainThreadMarker::new()?);
    Some(macos_surround(frame.size.height - content.size.height))
}

#[cfg(windows)]
fn system_surround(options: &WindowOptions) -> Option<Surround> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
    use windows_sys::Win32::UI::HiDpi::{
        AdjustWindowRectExForDpi, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WS_CAPTION, WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX,
        WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
    };

    // The styles GPUI gives a normal window with a native title bar.
    let mut style = WS_CAPTION | WS_CLIPSIBLINGS | WS_SYSMENU;
    if options.is_resizable {
        style |= WS_THICKFRAME | WS_MAXIMIZEBOX;
    }
    if options.is_minimizable {
        style |= WS_MINIMIZEBOX;
    }
    let ex_style = WS_EX_APPWINDOW | WS_EX_WINDOWEDGE;
    let (mut dpi, mut dpi_y) = (0, 0);
    let mut frame = RECT::default();
    // SAFETY: the calls take plain values and pointers to locals of the types they write, which
    // live until they return. The options name no display, so the window opens on the primary one.
    let answered = unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) >= 0
            && AdjustWindowRectExForDpi(&mut frame, style, 0, ex_style, dpi) != 0
    };
    let native = NativeBorders {
        title_bar: -frame.top,
        bottom: frame.bottom,
    };
    (answered && dpi > 0)
        .then(|| windows_surround(native, visible_border(windows_build(), dpi), dpi))
}

/// The build number of the running Windows, 0 when it is not told.
#[cfg(windows)]
fn windows_build() -> u32 {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;

    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure carries its own size, as the call asks, and lives until it returns.
    if unsafe { RtlGetVersion(&mut version) } < 0 {
        return 0;
    }
    version.dwBuildNumber
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system_surround(_: &WindowOptions) -> Option<Surround> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn options(origin: (f32, f32), content: (f32, f32)) -> WindowOptions {
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(origin.0), px(origin.1)),
                size(px(content.0), px(content.1)),
            ))),
            ..Default::default()
        }
    }

    fn frame(options: &WindowOptions) -> Bounds<Pixels> {
        let Some(WindowBounds::Windowed(frame)) = options.window_bounds else {
            panic!("still a windowed window");
        };
        frame
    }

    #[test]
    fn on_macos_the_window_is_higher_by_the_title_bar_and_its_corner_stays() {
        let mut options = options((10., 20.), (1280., 800.));
        let content = surround_content(&mut options, macos_surround(32.));
        assert_eq!(content, Some(size(px(1280.), px(800.))));
        assert_eq!(
            frame(&options),
            Bounds::new(point(px(10.), px(20.)), size(px(1280.), px(832.)))
        );
    }

    /// Borders like those of a resizable window with a title bar at 100, 150 and 200 %: examples,
    /// not read from a system.
    const SCALES: [(u32, NativeBorders, i32); 3] = [
        (
            96,
            NativeBorders {
                title_bar: 31,
                bottom: 8,
            },
            1,
        ),
        (
            144,
            NativeBorders {
                title_bar: 45,
                bottom: 12,
            },
            2,
        ),
        (
            192,
            NativeBorders {
                title_bar: 58,
                bottom: 16,
            },
            2,
        ),
    ];

    /// Every scale Windows can be set to, 100 to 500 %, the custom ones included.
    const EVERY_DPI: std::ops::RangeInclusive<u32> = 96..=480;

    #[test]
    fn on_windows_the_content_keeps_its_size_in_device_pixels_at_every_scale() {
        for dpi in EVERY_DPI {
            let scale = dpi as f32 / 96.;
            // The application's size, and one cut to a display's work area.
            for (width, height) in [(1280., 800.), (1920. / scale, 1040. / scale)] {
                for title_bar in 20..90 {
                    let visible = title_bar % 6;
                    let native = NativeBorders {
                        title_bar,
                        bottom: 8,
                    };
                    let mut options = options((320., 140.), (width, height));
                    surround_content(&mut options, windows_surround(native, visible, dpi));
                    // What GPUI makes of it: the frame in device pixels, less the title bar and
                    // the visible border.
                    let frame = frame(&options).to_device_pixels(scale).size;
                    let content = size(px(width), px(height)).to_device_pixels(scale);
                    let case = format!("{dpi} dpi, {native:?}, {visible}");
                    assert_eq!(frame.width.0 - 2 * visible, content.width.0, "{case}");
                    assert_eq!(
                        frame.height.0 - title_bar - visible,
                        content.height.0,
                        "{case}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_content_is_off_by_whole_device_pixels_only() {
        let asked = size(px(1280.), px(800.));
        for dpi in EVERY_DPI {
            let scale = dpi as f32 / 96.;
            let device = asked.to_device_pixels(scale);
            assert!(
                !content_is_off(device.to_pixels(scale), asked, scale),
                "{dpi}"
            );
            let (mut wider, mut higher) = (device, device);
            wider.width.0 += 1;
            higher.height.0 -= 1;
            assert!(
                content_is_off(wider.to_pixels(scale), asked, scale),
                "{dpi}"
            );
            assert!(
                content_is_off(higher.to_pixels(scale), asked, scale),
                "{dpi}"
            );
        }
    }

    #[test]
    fn on_windows_the_window_opens_around_the_middle_of_the_content_asked_for() {
        for (dpi, native, visible) in SCALES {
            let scale = dpi as f32 / 96.;
            let mut options = options((320., 140.), (1280., 800.));
            surround_content(&mut options, windows_surround(native, visible, dpi));
            let frame = frame(&options).to_device_pixels(scale);
            let content_left = frame.origin.x.0 + visible;
            assert_eq!(content_left, (320. * scale) as i32, "{dpi}");
            // The window starts at the top of its title bar and ends below the invisible border.
            let above = (140. * scale) as i32 - frame.origin.y.0;
            let below = native.title_bar + native.bottom - above;
            assert!((below - above).abs() <= 1, "{dpi}: {above} and {below}");
        }
    }

    #[test]
    fn the_visible_border_follows_the_scale_on_windows_11_only() {
        let on = |build| [96, 120, 144, 192, 288].map(|dpi| visible_border(build, dpi));
        assert_eq!(on(22000), [1, 1, 2, 2, 3]);
        assert_eq!(on(19045), [1; 5]);
        assert_eq!(on(0), [1; 5]);
    }

    #[test]
    fn options_without_a_size_are_left_alone() {
        let mut options = WindowOptions::default();
        assert_eq!(surround_content(&mut options, macos_surround(32.)), None);
        assert!(options.window_bounds.is_none());
    }

    /// The whole of it against the real system: a hidden window has a content of exactly the size
    /// asked for when its root view is built, so with no resize. It is smaller than the
    /// application's, to fit the display of any machine. (On macOS a window can only be made on the
    /// process's main thread, which a test does not run on.)
    #[cfg(windows)]
    #[test]
    fn a_real_window_opens_with_the_content_asked_for() {
        use gpui::{AppContext as _, Empty};
        use std::cell::Cell;
        use std::rc::Rc;

        for resizable in [true, false] {
            let seen = Rc::new(Cell::new(None));
            let result = Rc::clone(&seen);
            gpui_platform::application().run(move |cx| {
                let mut options = options((60., 80.), (640., 480.));
                options.show = false;
                options.is_resizable = resizable;
                let asked = make_room(&mut options);
                let opened = cx.open_window(options, move |window, cx| {
                    result.set(Some((asked, window.viewport_size())));
                    cx.new(|_| Empty)
                });
                cx.spawn(async move |cx| {
                    let _ = opened.await;
                    cx.update(|cx| cx.quit());
                })
                .detach();
            });
            let (asked, opened) = seen.get().expect("the window was built");
            assert_eq!(asked, Some(size(px(640.), px(480.))));
            assert_eq!(asked, Some(opened), "resizable: {resizable}");
        }
    }
}
