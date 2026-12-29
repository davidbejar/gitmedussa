//! A window's test context that lives as long as its test. GPUI hands the context over by value;
//! the tests and their helpers pass it around as `&mut VisualTestContext`.
#![allow(dead_code)]

use gpui::{Context, Entity, Render, TestAppContext, VisualTestContext, Window};

pub trait IntoMut {
    /// Keeps the context until the application quits, which is how `#[gpui::test]` ends a test.
    fn into_mut(self) -> &'static mut VisualTestContext;
}

impl IntoMut for VisualTestContext {
    fn into_mut(self) -> &'static mut VisualTestContext {
        let kept = Box::into_raw(Box::new(self));
        // SAFETY: `kept` comes from a `Box` and is freed once, by the quit below.
        let cx = unsafe { &mut *kept };
        let mut kept = Some(kept);
        cx.update(|_, app| {
            app.on_app_quit(move |_| {
                if let Some(kept) = kept.take() {
                    // SAFETY: the test's body, the only user of the reference, has returned. The
                    // context holds the application, so without this the application would never
                    // be dropped and GPUI's check for leaked entities would never run.
                    drop(unsafe { Box::from_raw(kept) });
                }
                std::future::ready(())
            })
            .detach();
        });
        cx
    }
}

pub trait KeepWindow {
    /// `add_window_view`, with the window's context kept as in [`IntoMut::into_mut`].
    fn keep_window_view<V: 'static + Render>(
        &mut self,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> (Entity<V>, &'static mut VisualTestContext);
}

impl KeepWindow for TestAppContext {
    fn keep_window_view<V: 'static + Render>(
        &mut self,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> (Entity<V>, &'static mut VisualTestContext) {
        let (view, cx) = self.add_window_view(build);
        (view, cx.into_mut())
    }
}
