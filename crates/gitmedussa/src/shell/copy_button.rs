//! A small reusable "Copy" button: one click writes a fixed text to the system clipboard and the
//! button shows a tick and "Copied" for 1.5 seconds.
//!
//! The "copied" state is keyed element state (`Window::use_keyed_state`, keyed by the button's id),
//! so every user of `copy_button` gets the feedback with no code of its own. The revert is one
//! one-shot executor timer, held in the state: a second click replaces (and so cancels) the earlier
//! timer. When it has fired nothing is pending, so an idle button costs nothing.

use crate::theme;
use gpui::{
    div, px, App, ClipboardItem, ClipboardKind, Context, ElementId, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Task,
    Window,
};
use std::time::Duration;

/// How long the "Copied" state shows after a click.
const COPIED_FOR: Duration = Duration::from_millis(1500);

/// The per-button state: the text that was copied while "Copied" shows (`None` otherwise), and the
/// timer that will end that. The button shows "Copied" only while its current text equals it.
#[derive(Default)]
struct CopyState {
    copied: Option<SharedString>,
    revert: Option<Task<()>>,
}

impl CopyState {
    /// Show "Copied" and (re)start the one-shot timer; dropping the old task cancels its timer.
    fn start(&mut self, text: SharedString, cx: &mut Context<Self>) {
        self.copied = Some(text);
        self.revert = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            this.update(cx, |state, cx| {
                state.copied = None;
                state.revert = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }
}

/// A button labelled "Copy" that copies `text` to the clipboard when clicked and then shows a tick
/// and "Copied" for 1.5 seconds. Its debug selector is the same as `id` (and the tick, while
/// shown, is `<id>-copied`). `id` must be unique in the window.
pub fn copy_button(id: &'static str, text: impl Into<SharedString>) -> CopyButton {
    CopyButton {
        id,
        text: text.into(),
    }
}

/// The element `copy_button` returns.
#[derive(IntoElement)]
pub struct CopyButton {
    id: &'static str,
    text: SharedString,
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let state = window.use_keyed_state(ElementId::from(id), cx, |_, _| CopyState::default());
        let copied = state.read(cx).copied.as_ref() == Some(&self.text);
        let text = self.text;
        div()
            .id(ElementId::from(id))
            .debug_selector(|| id.into())
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .h(px(24.))
            // Wide enough for the tick and "Copied", so the layout does not jump.
            .min_w(px(84.))
            .px(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(if copied {
                theme::accent()
            } else {
                theme::border()
            })
            .text_color(if copied {
                theme::accent()
            } else {
                theme::muted()
            })
            .text_size(px(12.))
            .cursor_pointer()
            .hover(|style| style.bg(theme::chip()))
            .on_click(move |_, _, cx: &mut App| {
                cx.write_clipboard(
                    ClipboardKind::Standard,
                    ClipboardItem::new_string(text.to_string()),
                );
                state.update(cx, |state, cx| state.start(text.clone(), cx));
            })
            .child(if copied {
                div()
                    .debug_selector(|| format!("{id}-copied"))
                    .child("\u{2713} Copied")
            } else {
                div().child("Copy")
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Platform as _;
    use gpui::{Context, Modifiers, Render, TestAppContext, Window};
    use std::time::Duration;

    struct Two;

    impl Render for Two {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .gap(px(20.))
                .child(copy_button("copy-a", "alpha"))
                .child(copy_button("copy-b", String::from("beta 2")))
        }
    }

    #[gpui::test]
    fn each_button_copies_its_own_text(cx: &mut TestAppContext) {
        let (_, mut cx) = cx.add_window_view(|_, _| Two);
        let cx = &mut cx;
        for (selector, expected) in [("copy-a", "alpha"), ("copy-b", "beta 2")] {
            let at = cx.debug_bounds(selector).expect("drawn").center();
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
            let copied = cx
                .platform()
                .read_clipboard(gpui::ClipboardKind::Standard)
                .and_then(|item| item.text());
            assert_eq!(copied.as_deref(), Some(expected));
        }
    }

    fn click(cx: &mut gpui::VisualTestContext, selector: &'static str) {
        let at = cx.debug_bounds(selector).expect("drawn").center();
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    }

    fn wait(cx: &mut gpui::VisualTestContext, ms: u64) {
        cx.advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }

    /// Whether the button `selector` shows its "Copied" state: the tick has the selector
    /// `<id>-copied`, so the caller passes that name.
    fn shows_copied(cx: &mut gpui::VisualTestContext, copied_selector: &'static str) -> bool {
        cx.debug_bounds(copied_selector).is_some()
    }

    #[gpui::test]
    fn a_click_shows_copied_for_one_and_a_half_seconds_then_reverts(cx: &mut TestAppContext) {
        let (_, mut cx) = cx.add_window_view(|_, _| Two);
        let cx = &mut cx;
        assert!(!shows_copied(cx, "copy-a-copied"));
        click(cx, "copy-a");
        let copied = cx
            .platform()
            .read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("alpha"));
        assert!(shows_copied(cx, "copy-a-copied"));
        assert!(!shows_copied(cx, "copy-b-copied"));
        wait(cx, 1_400);
        assert!(shows_copied(cx, "copy-a-copied"));
        wait(cx, 200);
        assert!(!shows_copied(cx, "copy-a-copied"));
    }

    #[gpui::test]
    fn a_second_click_restarts_the_period_and_the_first_timer_does_not_revert_it(
        cx: &mut TestAppContext,
    ) {
        let (_, mut cx) = cx.add_window_view(|_, _| Two);
        let cx = &mut cx;
        click(cx, "copy-a");
        wait(cx, 1_000);
        click(cx, "copy-a");
        let copied = cx
            .platform()
            .read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("alpha"));
        // 2.0 s after the first click, 1.0 s after the second: the first timer has fired.
        wait(cx, 1_000);
        assert!(shows_copied(cx, "copy-a-copied"));
        wait(cx, 400);
        assert!(shows_copied(cx, "copy-a-copied"));
        wait(cx, 200);
        assert!(!shows_copied(cx, "copy-a-copied"));
    }

    /// One button whose text the test can change, like the commit-details hash does.
    struct Swap(&'static str);

    impl Render for Swap {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(copy_button("copy-s", self.0))
        }
    }

    #[gpui::test]
    fn copied_shows_only_for_the_text_that_was_copied(cx: &mut TestAppContext) {
        let (view, mut cx) = cx.add_window_view(|_, _| Swap("alpha"));
        let cx = &mut cx;
        click(cx, "copy-s");
        assert!(shows_copied(cx, "copy-s-copied"));
        // The same id now stands for other text: it was not copied, so the button says "Copy".
        view.update(cx, |view, cx| {
            view.0 = "beta";
            cx.notify();
        });
        wait(cx, 100);
        assert!(!shows_copied(cx, "copy-s-copied"));
        // Back to the copied text within the period: the clipboard holds it, so "Copied" returns
        // for the rest of the period, then ends with the timer.
        view.update(cx, |view, cx| {
            view.0 = "alpha";
            cx.notify();
        });
        wait(cx, 100);
        assert!(shows_copied(cx, "copy-s-copied"));
        wait(cx, 1_400);
        assert!(!shows_copied(cx, "copy-s-copied"));
    }

    #[gpui::test]
    fn copying_the_new_text_after_a_change_shows_copied_for_a_full_period(cx: &mut TestAppContext) {
        let (view, mut cx) = cx.add_window_view(|_, _| Swap("alpha"));
        let cx = &mut cx;
        click(cx, "copy-s");
        wait(cx, 1_000);
        view.update(cx, |view, cx| {
            view.0 = "beta";
            cx.notify();
        });
        wait(cx, 10);
        click(cx, "copy-s");
        let copied = cx
            .platform()
            .read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("beta"));
        wait(cx, 1_400);
        assert!(shows_copied(cx, "copy-s-copied"));
        wait(cx, 200);
        assert!(!shows_copied(cx, "copy-s-copied"));
    }
}
