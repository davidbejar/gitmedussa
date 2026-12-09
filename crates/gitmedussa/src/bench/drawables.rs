//! Scratch probe of the drawables investigation (iteration 3, package I). Never merged.
//!
//! Two switches, read from the environment of a bench run:
//! - `DRAWABLES_MAX=<n>`: sets the window layer's maximum drawable count to `n` when the window
//!   opens, before its first frame (GPUI sets 3).
//! - `DRAWABLES_SEQ=<steps>`: in the `idle` scenario on a repository, once the repository is
//!   loaded and drawn, runs the steps in order, separated by `;`. Each step is described at
//!   [`Step::parse`]. A `sample:<label>` step prints one line to standard error with the physical
//!   footprint, the IOSurface bytes and regions (the window drawables), the frame count and the
//!   window and screen state.
//! - `DRAWABLES_TICK=<s>`: prints a line with the frame count, the IOSurface bytes and the window
//!   state every `s` seconds.

use crate::{GraphView, MainView};
use gpui::{
    div, point, prelude::*, px, size, App, AsyncApp, Bounds, Context, Entity, Window, WindowBounds,
    WindowHandle, WindowOptions,
};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// How many times the main view was rendered: one per drawn frame.
pub static RENDERS: AtomicU64 = AtomicU64::new(0);

/// When set, the next render notifies the main view once, so the window is dirty again right
/// after that frame.
static NOTIFY_ONCE: AtomicBool = AtomicBool::new(false);

/// How many full-window shadow layers to draw on top (0: none). Makes the GPU side of a frame slow.
static HEAVY: AtomicU32 = AtomicU32::new(0);

/// Counts one drawn frame. Called from `MainView::render`; returns whether the view should notify
/// itself once more.
pub fn count_render() -> bool {
    RENDERS.fetch_add(1, Ordering::Relaxed);
    NOTIFY_ONCE.swap(false, Ordering::Relaxed)
}

/// The heavy overlay layers, if any are asked for.
pub fn heavy_overlay() -> Vec<gpui::AnyElement> {
    let n = HEAVY.load(Ordering::Relaxed);
    (0..n)
        .map(|i| {
            div()
                .absolute()
                .top(px(10. + (i % 7) as f32))
                .left(px(10.))
                .right(px(10.))
                .bottom(px(10.))
                .bg(gpui::hsla(0., 0., 0.5, 0.003))
                .shadow(vec![gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.004),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(200.),
                    spread_radius: px(50.),
                    inset: false,
                }])
                .into_any_element()
        })
        .collect()
}

#[cfg(target_os = "macos")]
mod mac {
    use gpui::Window;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// The window's content view (`NSView`).
    pub fn view(window: &Window) -> Option<*mut AnyObject> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr().cast()),
            _ => None,
        }
    }

    /// The view's backing layer: GPUI's `CAMetalLayer`.
    pub fn layer(window: &Window) -> Option<*mut AnyObject> {
        let view = view(window)?;
        // SAFETY: `view` is GPUI's live content view, used on the main thread.
        let layer: *mut AnyObject = unsafe { msg_send![view, layer] };
        (!layer.is_null()).then_some(layer)
    }

    pub fn set_max(window: &Window, n: usize) -> Option<usize> {
        let layer = layer(window)?;
        // SAFETY: `layer` is a live CAMetalLayer; the property takes 2 or 3.
        unsafe {
            let _: () = msg_send![layer, setMaximumDrawableCount: n];
            Some(msg_send![layer, maximumDrawableCount])
        }
    }

    pub fn max(window: &Window) -> Option<usize> {
        let layer = layer(window)?;
        // SAFETY: as above.
        Some(unsafe { msg_send![layer, maximumDrawableCount] })
    }

    /// Marks the view as needing display: AppKit then calls GPUI's `displayLayer:`, which draws
    /// one frame synchronously, presented with the Core Animation transaction.
    pub fn set_needs_display(window: &Window) {
        if let Some(view) = view(window) {
            // SAFETY: live NSView on the main thread.
            unsafe {
                let _: () = msg_send![view, setNeedsDisplay: true];
            }
        }
    }

    fn ns_window(window: &Window) -> Option<*mut AnyObject> {
        let view = view(window)?;
        // SAFETY: live NSView on the main thread.
        let w: *mut AnyObject = unsafe { msg_send![view, window] };
        (!w.is_null()).then_some(w)
    }

    pub fn deminiaturize(window: &Window) {
        if let Some(w) = ns_window(window) {
            // SAFETY: live NSWindow on the main thread.
            unsafe {
                let _: () = msg_send![w, deminiaturize: std::ptr::null_mut::<AnyObject>()];
            }
        }
    }

    pub fn unhide_app() {
        // SAFETY: the shared NSApplication, on the main thread.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, unhide: std::ptr::null_mut::<AnyObject>()];
        }
    }

    /// Sets the layer's drawable size, in pixels.
    pub fn set_drawable_size(window: &Window, w: f64, h: f64) {
        if let Some(layer) = layer(window) {
            let size = objc2_foundation_size(w, h);
            // SAFETY: live CAMetalLayer on the main thread.
            unsafe {
                let _: () = msg_send![layer, setDrawableSize: size];
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct CGSize {
        w: f64,
        h: f64,
    }
    // SAFETY: the layout and encoding of CGSize.
    unsafe impl objc2::Encode for CGSize {
        const ENCODING: objc2::Encoding = objc2::Encoding::Struct(
            "CGSize",
            &[objc2::Encoding::Double, objc2::Encoding::Double],
        );
    }
    fn objc2_foundation_size(w: f64, h: f64) -> CGSize {
        CGSize { w, h }
    }

    pub fn drawable_size(window: &Window) -> Option<(f64, f64)> {
        let layer = layer(window)?;
        // SAFETY: as above.
        let s: CGSize = unsafe { msg_send![layer, drawableSize] };
        Some((s.w, s.h))
    }
}

/// Sets the maximum drawable count from `DRAWABLES_MAX`, if given.
pub fn apply_max_from_env(window: WindowHandle<MainView>, cx: &mut App) {
    let Some(n) = std::env::var("DRAWABLES_MAX")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    else {
        return;
    };
    let _ = window.update(cx, |_, window, _| {
        #[cfg(target_os = "macos")]
        {
            let now = mac::set_max(window, n);
            eprintln!("DRAWABLES max set to {n}, layer says {now:?}");
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (window, n);
    });
}

/// Starts the periodic state line, if `DRAWABLES_TICK` is given.
pub fn start_tick(window: WindowHandle<MainView>, cx: &mut App) {
    let Some(every) = std::env::var("DRAWABLES_TICK")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    else {
        return;
    };
    let t0 = Instant::now();
    cx.spawn(async move |cx| loop {
        cx.background_executor()
            .timer(Duration::from_secs(every))
            .await;
        let win = window
            .update(cx, |_, window, _| {
                format!(
                    "visible={} active={}",
                    window.is_visible(),
                    window.is_window_active()
                )
            })
            .unwrap_or_else(|_| "window=gone".into());
        let pid = std::process::id();
        let io = cx
            .background_executor()
            .spawn(async move { footprint(pid) })
            .await;
        eprintln!(
            "TICK t={:.1}s frames={} iosurface={:.1}MB {win}",
            t0.elapsed().as_secs_f64(),
            RENDERS.load(Ordering::Relaxed),
            io.1 as f64 / 1e6
        );
    })
    .detach();
}

#[derive(Debug, Clone)]
enum Step {
    Rest(f64),
    Sample(String),
    Mark(String),
    Scroll(f64),
    Refresh(u32),
    Jank(u64, u32),
    Double(u32),
    Heavy(u32, u32),
    Resize(f32, f32),
    DrawableSize(f64, f64),
    Minimize,
    Deminiaturize,
    Activate,
    Hide,
    Unhide,
    Key2,
    Occlude(f64),
    Max(usize),
}

impl Step {
    /// `rest:<s>`, `sample:<label>`, `mark:<label>`, `scroll:<s>` (scroll every frame for s
    /// seconds), `refresh:<n>` (redraw the whole window n frames in a row), `jank:<ms>:<n>` (n
    /// redrawn frames, each blocking the main thread ms milliseconds first), `double:<n>` (n times,
    /// a synchronous `displayLayer:` frame that leaves the window dirty, so a display-link frame
    /// follows at once), `heavy:<layers>:<n>` (n frames with full-window shadow layers on top,
    /// slow on the GPU),
    /// `resize:<w>:<h>` (points), `dsize:<w>:<h>` (layer drawable size in pixels), `minimize`,
    /// `deminiaturize`, `activate`, `hide` (the application), `unhide`, `key2` (a second window
    /// takes the key for a second and closes, then the main window is activated), `occlude:<s>`
    /// (a second window of the same bounds covers the main window for s seconds, then closes),
    /// `max:<n>` (maximum drawable count).
    fn parse(text: &str) -> Option<Step> {
        let mut parts = text.trim().split(':');
        let name = parts.next()?;
        let mut arg = || parts.next().map(str::to_owned);
        Some(match name {
            "rest" => Step::Rest(arg()?.parse().ok()?),
            "sample" => Step::Sample(arg()?),
            "mark" => Step::Mark(arg()?),
            "scroll" => Step::Scroll(arg()?.parse().ok()?),
            "refresh" => Step::Refresh(arg()?.parse().ok()?),
            "jank" => Step::Jank(arg()?.parse().ok()?, arg()?.parse().ok()?),
            "double" => Step::Double(arg()?.parse().ok()?),
            "heavy" => Step::Heavy(arg()?.parse().ok()?, arg()?.parse().ok()?),
            "resize" => Step::Resize(arg()?.parse().ok()?, arg()?.parse().ok()?),
            "dsize" => Step::DrawableSize(arg()?.parse().ok()?, arg()?.parse().ok()?),
            "minimize" => Step::Minimize,
            "deminiaturize" => Step::Deminiaturize,
            "activate" => Step::Activate,
            "hide" => Step::Hide,
            "unhide" => Step::Unhide,
            "key2" => Step::Key2,
            "occlude" => Step::Occlude(arg()?.parse().ok()?),
            "max" => Step::Max(arg()?.parse().ok()?),
            _ => return None,
        })
    }
}

/// Runs `DRAWABLES_SEQ`, if given. Called once the repository is loaded and drawn.
pub fn run_sequence(window: WindowHandle<MainView>, graph: Entity<GraphView>, cx: &mut App) {
    let Ok(text) = std::env::var("DRAWABLES_SEQ") else {
        return;
    };
    let steps: Vec<Step> = text
        .split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|s| Step::parse(s).unwrap_or_else(|| panic!("bad step {s:?}")))
        .collect();
    let t0 = Instant::now();
    cx.spawn(async move |cx| {
        eprintln!("SEQ start");
        for step in steps {
            let t = t0.elapsed().as_secs_f64();
            if !matches!(step, Step::Sample(_) | Step::Rest(_)) {
                eprintln!("STEP t={t:.1}s {step:?}");
            }
            run_step(step, window, &graph, t0, cx).await;
        }
        eprintln!("SEQ done");
    })
    .detach();
}

async fn rest(cx: &AsyncApp, seconds: f64) {
    cx.background_executor()
        .timer(Duration::from_secs_f64(seconds))
        .await;
}

type FrameState<F> = std::rc::Rc<
    std::cell::RefCell<(
        u32,
        Instant,
        Option<futures::channel::oneshot::Sender<()>>,
        F,
    )>,
>;

/// Runs `per_frame` on each of the next `frames` frames (or until `until` has passed), asking
/// for a redraw each time, and returns when the last has run.
async fn frames(
    window: WindowHandle<MainView>,
    cx: &mut AsyncApp,
    frames: u32,
    until: Option<Duration>,
    per_frame: impl Fn(&mut Window, &mut App) + 'static,
) {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    let state = std::rc::Rc::new(std::cell::RefCell::new((
        0u32,
        Instant::now(),
        Some(tx),
        per_frame,
    )));
    fn arm<F: Fn(&mut Window, &mut App) + 'static>(
        window: &mut Window,
        state: FrameState<F>,
        frames: u32,
        until: Option<Duration>,
    ) {
        window.on_next_frame(move |window, cx| {
            let done = {
                let mut s = state.borrow_mut();
                s.0 += 1;
                (s.3)(window, cx);
                s.0 >= frames || until.is_some_and(|u| s.1.elapsed() >= u)
            };
            if done {
                if let Some(tx) = state.borrow_mut().2.take() {
                    let _ = tx.send(());
                }
            } else {
                window.refresh();
                arm(window, state.clone(), frames, until);
            }
        });
        window.refresh();
    }
    let _ = window.update(cx, |_, window, _| arm(window, state, frames, until));
    let _ = rx.await;
}

async fn run_step(
    step: Step,
    window: WindowHandle<MainView>,
    graph: &Entity<GraphView>,
    t0: Instant,
    cx: &mut AsyncApp,
) {
    match step {
        Step::Rest(s) => rest(cx, s).await,
        Step::Mark(label) => eprintln!(
            "MARK {label} t={:.1}s frames={}",
            t0.elapsed().as_secs_f64(),
            RENDERS.load(Ordering::Relaxed)
        ),
        Step::Sample(label) => {
            let state = window_state(window, cx);
            let frames_before = RENDERS.load(Ordering::Relaxed);
            let pid = std::process::id();
            let reading = cx
                .background_executor()
                .spawn(async move { read_process(pid) })
                .await;
            eprintln!(
                "SAMPLE {label} t={:.1}s frames={frames_before} {reading} {state}",
                t0.elapsed().as_secs_f64()
            );
        }
        Step::Scroll(s) => {
            let graph = graph.clone();
            let flip = std::rc::Rc::new(std::cell::Cell::new(0u32));
            frames(
                window,
                cx,
                u32::MAX,
                Some(Duration::from_secs_f64(s)),
                move |_, cx| {
                    let n = flip.get();
                    flip.set(n + 1);
                    // Down for 2 s, up for 2 s, at 30 px a frame.
                    let dir = if (n / 240).is_multiple_of(2) {
                        30.0
                    } else {
                        -30.0
                    };
                    graph.update(cx, |g, cx| g.scroll_by(dir, cx));
                },
            )
            .await
        }
        Step::Refresh(n) => frames(window, cx, n, None, |_, _| {}).await,
        Step::Jank(ms, n) => {
            frames(window, cx, n, None, move |_, _| {
                std::thread::sleep(Duration::from_millis(ms))
            })
            .await
        }
        Step::Double(n) => {
            for _ in 0..n {
                let _ = window.update(cx, |_, window, _| {
                    NOTIFY_ONCE.store(true, Ordering::Relaxed);
                    window.refresh();
                    #[cfg(target_os = "macos")]
                    mac::set_needs_display(window);
                    #[cfg(not(target_os = "macos"))]
                    let _ = window;
                });
                rest(cx, 0.3).await;
            }
        }
        Step::Heavy(layers, n) => {
            HEAVY.store(layers, Ordering::Relaxed);
            let started = Instant::now();
            frames(window, cx, n, None, |_, _| {}).await;
            HEAVY.store(0, Ordering::Relaxed);
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            eprintln!("HEAVY {n} frames in {ms:.0} ms");
            frames(window, cx, 1, None, |_, _| {}).await;
        }
        Step::Resize(w, h) => {
            let _ = window.update(cx, |_, window, _| window.resize(size(px(w), px(h))));
        }
        Step::DrawableSize(w, h) => {
            let _ = window.update(cx, |_, window, _| {
                #[cfg(target_os = "macos")]
                mac::set_drawable_size(window, w, h);
                #[cfg(not(target_os = "macos"))]
                let _ = (window, w, h);
            });
        }
        Step::Minimize => {
            let _ = window.update(cx, |_, window, _| window.minimize_window());
        }
        Step::Deminiaturize => {
            let _ = window.update(cx, |_, window, _| {
                #[cfg(target_os = "macos")]
                mac::deminiaturize(window);
                #[cfg(not(target_os = "macos"))]
                let _ = window;
            });
        }
        Step::Activate => {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
        Step::Hide => {
            cx.update(|cx| cx.hide());
        }
        Step::Unhide => {
            #[cfg(target_os = "macos")]
            cx.update(|_| mac::unhide_app());
        }
        Step::Key2 => {
            let second = cx.update(|cx| {
                let bounds = Bounds::new(point(px(40.), px(40.)), size(px(300.), px(200.)));
                open_blank(bounds, cx)
            });
            rest(cx, 1.0).await;
            if let Ok(second) = second {
                let _ = second.update(cx, |_, window, _| window.remove_window());
            }
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
        Step::Occlude(s) => {
            // 20 points larger each way, so its own drawables differ in size from the main
            // window's and the bytes tell them apart.
            let bounds = window
                .update(cx, |_, window, _| window.bounds())
                .unwrap_or_default()
                .dilate(px(20.));
            let second = cx.update(|cx| open_blank(bounds, cx));
            rest(cx, s).await;
            if let Ok(second) = second {
                let _ = second.update(cx, |_, window, _| window.remove_window());
            }
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
        Step::Max(n) => {
            let _ = window.update(cx, |_, window, _| {
                #[cfg(target_os = "macos")]
                {
                    let now = mac::set_max(window, n);
                    eprintln!("DRAWABLES max set to {n}, layer says {now:?}");
                }
                #[cfg(not(target_os = "macos"))]
                let _ = (window, n);
            });
        }
    }
}

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(gpui::rgb(0x202020))
    }
}

fn open_blank(bounds: Bounds<gpui::Pixels>, cx: &mut App) -> gpui::Result<WindowHandle<Blank>> {
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        |_, cx| cx.new(|_| Blank),
    )
}

/// The window and screen state, as one text.
fn window_state(window: WindowHandle<MainView>, cx: &mut AsyncApp) -> String {
    let win = window
        .update(cx, |_, window, _| {
            #[cfg(target_os = "macos")]
            let (max, dsize) = (mac::max(window), mac::drawable_size(window));
            #[cfg(not(target_os = "macos"))]
            let (max, dsize) = (None::<usize>, None::<(f64, f64)>);
            format!(
                "visible={} active={} max={:?} dsize={:?}",
                window.is_visible(),
                window.is_window_active(),
                max,
                dsize
            )
        })
        .unwrap_or_else(|_| "window=gone".into());
    format!("{win} locked={}", screen_locked())
}

fn screen_locked() -> &'static str {
    let Ok(out) = Command::new("/usr/sbin/ioreg")
        .args(["-n", "Root", "-d1"])
        .output()
    else {
        return "unknown";
    };
    let text = String::from_utf8_lossy(&out.stdout);
    if text.contains("CGSSessionScreenIsLocked\"=Yes") || text.contains("IOConsoleLocked\" = Yes") {
        "yes"
    } else {
        "no"
    }
}

/// The physical footprint and the IOSurface bytes of process `pid`, from `footprint`.
fn footprint(pid: u32) -> (u64, u64) {
    let pid = pid.to_string();
    let fp = Command::new("/usr/bin/footprint")
        .args(["-f", "bytes", &pid])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let mut total = 0;
    let mut io = 0u64;
    for line in fp.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if line.contains("phys_footprint:") {
            total = words
                .get(1)
                .and_then(|w| w.parse::<u64>().ok())
                .unwrap_or(0);
        }
        if words.len() >= 8
            && words[1] == "B"
            && words[3] == "B"
            && words[5] == "B"
            && words[7..].join(" ") == "IOSurface"
        {
            io += words[0].parse::<u64>().unwrap_or(0);
        }
    }
    (total, io)
}

fn read_process(pid: u32) -> String {
    let (total, io) = footprint(pid);
    format!(
        "footprint={:.1}MB iosurface={:.1}MB",
        total as f64 / 1e6,
        io as f64 / 1e6
    )
}
