//! The window context the interface tests use: GPUI's own, plus one rule. A window that an update
//! left dirty is drawn as soon as the update ends.
//!
//! GPUI's test windows did that by themselves until GPUI had a repository of its own; now a test
//! has to deliver each frame. The tests here read what is drawn right after an update, and many
//! count draws, so the rule is kept in this one file and what they check stays as it was. Like the
//! old rule, it draws only: callbacks given to `Window::on_next_frame` wait until a test runs them.
//!
//! Every test binary that needs it declares it at its root, as `mod visual`, and all its modules
//! name it `crate::visual::VisualTestContext`, so there is one type per binary.
#![allow(dead_code)]

use gpui::{
    Action, AnyWindowHandle, App, AppContext, Bounds, Context, Entity, InputEvent, Modifiers,
    MouseButton, Pixels, Point, QuitMode, Render, TestAppContext, Window, WindowContext,
};
use std::cell::Cell;
use std::ops::{Deref, DerefMut};
use std::time::Duration;

thread_local! {
    static CHECKING: Cell<bool> = const { Cell::new(false) };
}

/// Whether this thread is asking GPUI which windows are dirty. That allocates and is not the
/// product's work: the tests that count allocations leave it out.
pub fn checking_for_dirty_windows() -> bool {
    CHECKING.with(Cell::get)
}

pub struct VisualTestContext(gpui::VisualTestContext);

impl Deref for VisualTestContext {
    type Target = gpui::VisualTestContext;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for VisualTestContext {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl VisualTestContext {
    pub fn from_window(window: AnyWindowHandle, cx: &TestAppContext) -> Self {
        Self(gpui::VisualTestContext::from_window(window, cx))
    }

    /// Keeps the context until the application quits, which is how `#[gpui::test]` ends a test.
    ///
    /// The application must not quit before that: the returned reference would dangle. So closing
    /// the last window does not quit it here (on Windows it would by default), and a test that
    /// runs `App::quit` itself holds the context by value, or GPUI's own.
    pub fn into_mut(self) -> &'static mut Self {
        let kept = Box::into_raw(Box::new(self));
        // SAFETY: `kept` comes from a `Box` and is freed once, by the quit below.
        let cx = unsafe { &mut *kept };
        let mut kept = Some(kept);
        cx.0.update(|_, app| {
            app.set_quit_mode(QuitMode::Explicit);
            app.on_app_quit(move |_| {
                if let Some(kept) = kept.take() {
                    // SAFETY: only the end of the test quits (see above), so its body, the only
                    // user of the reference, has returned. The context holds the
                    // application, so without this the application would never be dropped and
                    // GPUI's check for leaked entities would never run.
                    drop(unsafe { Box::from_raw(kept) });
                }
                std::future::ready(())
            })
            .detach();
        });
        draw_dirty_windows(&mut cx.0.cx);
        cx
    }

    pub fn update<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = self.0.update(f);
        draw_dirty_windows(&mut self.0.cx);
        result
    }

    pub fn run_until_parked(&mut self) {
        self.0.cx.run_drawn();
    }

    pub fn advance_clock(&mut self, by: Duration) {
        self.0.advance_clock(by);
        draw_dirty_windows(&mut self.0.cx);
    }

    pub fn tick(&mut self) -> bool {
        let ran = self.0.tick();
        draw_dirty_windows(&mut self.0.cx);
        ran
    }

    #[track_caller]
    pub fn dispatch_action<A: Action>(&mut self, action: A) {
        self.0.dispatch_action(action);
        self.run_until_parked();
    }

    #[track_caller]
    pub fn simulate_keystrokes(&mut self, keystrokes: &str) {
        self.0.simulate_keystrokes(keystrokes);
        self.run_until_parked();
    }

    #[track_caller]
    pub fn simulate_input(&mut self, input: &str) {
        self.0.simulate_input(input);
        self.run_until_parked();
    }

    #[track_caller]
    pub fn simulate_event<E: InputEvent>(&mut self, event: E) {
        self.0.simulate_event(event);
        self.run_until_parked();
    }

    #[track_caller]
    pub fn simulate_mouse_move(
        &mut self,
        position: Point<Pixels>,
        button: impl Into<Option<MouseButton>>,
        modifiers: Modifiers,
    ) {
        self.0.simulate_mouse_move(position, button, modifiers);
        self.run_until_parked();
    }

    #[track_caller]
    pub fn simulate_mouse_down(
        &mut self,
        position: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
    ) {
        self.0.simulate_mouse_down(position, button, modifiers);
        self.run_until_parked();
    }

    #[track_caller]
    pub fn simulate_mouse_up(
        &mut self,
        position: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
    ) {
        self.0.simulate_mouse_up(position, button, modifiers);
        self.run_until_parked();
    }

    #[track_caller]
    pub fn simulate_click(&mut self, position: Point<Pixels>, modifiers: Modifiers) {
        self.simulate_mouse_down(position, MouseButton::Left, modifiers);
        self.simulate_mouse_up(position, MouseButton::Left, modifiers);
    }

    #[track_caller]
    pub fn simulate_resize(&mut self, size: gpui::Size<Pixels>) {
        self.0.simulate_resize(size);
        draw_dirty_windows(&mut self.0.cx);
    }

    pub fn deactivate_window(&mut self) {
        self.0.deactivate_window();
        self.run_until_parked();
    }

    pub fn debug_bounds(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        self.0.debug_bounds(selector)
    }
}

/// Draws the windows that need it, until none does. Says whether it drew any.
fn draw_dirty_windows(cx: &mut TestAppContext) -> bool {
    let mut drew = false;
    loop {
        CHECKING.with(|checking| checking.set(true));
        let dirty = cx.read(dirty_windows);
        CHECKING.with(|checking| checking.set(false));
        if dirty.is_empty() {
            return drew;
        }
        drew = true;
        for window in dirty {
            // An error is a window that the draw of another one closed.
            let _ = cx.update_window(window, |_, window, app| {
                window.draw(app);
            });
        }
    }
}

pub trait RunDrawn {
    /// `run_until_parked` with this file's rule, for a test that holds the application's context
    /// and not a window's.
    fn run_drawn(&mut self);
}

impl RunDrawn for TestAppContext {
    fn run_drawn(&mut self) {
        self.run_until_parked();
        // A draw can start tasks, and they can ask for another draw.
        while draw_dirty_windows(self) {
            self.run_until_parked();
        }
    }
}

/// The windows whose next frame would draw. GPUI tells this only in its diagnostic snapshot, whose
/// layout may change with the pin: a changed one fails here, in every test, and not silently.
fn dirty_windows(app: &App) -> Vec<AnyWindowHandle> {
    let state = app.debug_state();
    let windows = state["windows"].as_array().expect("the windows are listed");
    let dirty = |handle: &AnyWindowHandle| {
        let window = windows
            .iter()
            .find(|window| window["id"] == handle.window_id().as_u64())
            .expect("the window is listed");
        window["frame"]["dirty"]
            .as_bool()
            .expect("whether the window is dirty")
    };
    app.windows().into_iter().filter(dirty).collect()
}

impl AppContext for VisualTestContext {
    fn read_app<R>(&self, read: impl FnOnce(&App) -> R) -> R {
        self.0.read_app(read)
    }

    fn update_app<R>(&mut self, update: impl FnOnce(&mut App) -> R) -> R {
        let result = self.0.update_app(update);
        draw_dirty_windows(&mut self.0.cx);
        result
    }
}

impl WindowContext for VisualTestContext {
    type Result<T> = T;

    fn window_handle(&self) -> AnyWindowHandle {
        self.0.window_handle()
    }

    fn update_context_window<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.update(f)
    }

    fn update_window_entity<V: 'static, R>(
        &mut self,
        view: &Entity<V>,
        update: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R,
    ) -> R {
        let result = self.0.update_window_entity(view, update);
        draw_dirty_windows(&mut self.0.cx);
        result
    }
}

pub trait AddVisualWindow {
    /// `add_window_view`, with this file's context, kept as in [`VisualTestContext::into_mut`].
    fn add_visual_window<V: 'static + Render>(
        &mut self,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> (Entity<V>, &'static mut VisualTestContext);
}

impl AddVisualWindow for TestAppContext {
    fn add_visual_window<V: 'static + Render>(
        &mut self,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> (Entity<V>, &'static mut VisualTestContext) {
        let (view, cx) = self.add_window_view(build);
        let cx = VisualTestContext(cx).into_mut();
        cx.run_until_parked();
        (view, cx)
    }
}
