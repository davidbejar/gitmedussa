//! A small reusable "Copy" button: one click writes a fixed text to the system clipboard.
//! Stateless: it shows no "Copied" feedback (a possible later refinement).

use crate::theme;
use gpui::{
    div, px, App, ClipboardItem, ElementId, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled,
};

/// A button labelled "Copy" that copies `text` to the clipboard when clicked. Its debug selector
/// is the same as `id`.
pub fn copy_button(id: &'static str, text: impl Into<SharedString>) -> impl IntoElement {
    let text: SharedString = text.into();
    div()
        .id(ElementId::from(id))
        .debug_selector(|| id.into())
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .h(px(24.))
        .px(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme::border())
        .text_color(theme::muted())
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::chip()))
        .on_click(move |_, _, cx: &mut App| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        })
        .child("Copy")
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let (_, cx) = cx.add_window_view(|_, _| Two);
        for (selector, expected) in [("copy-a", "alpha"), ("copy-b", "beta 2")] {
            let at = cx.debug_bounds(selector).expect("drawn").center();
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
            let copied = cx.read_from_clipboard().and_then(|item| item.text());
            assert_eq!(copied.as_deref(), Some(expected));
        }
    }

    fn click(cx: &mut gpui::VisualTestContext, selector: &'static str) {
        let at = cx.debug_bounds(selector).expect("drawn").center();
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    }

    fn wait(cx: &mut gpui::VisualTestContext, ms: u64) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }

    /// Whether the button `selector` shows its "Copied" state: the tick has the selector
    /// `<id>-copied`, so the caller passes that name.
    fn shows_copied(cx: &mut gpui::VisualTestContext, copied_selector: &'static str) -> bool {
        cx.debug_bounds(copied_selector).is_some()
    }

    #[gpui::test]
    fn a_click_shows_copied_for_one_and_a_half_seconds_then_reverts(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Two);
        assert!(!shows_copied(cx, "copy-a-copied"));
        click(cx, "copy-a");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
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
        let (_, cx) = cx.add_window_view(|_, _| Two);
        click(cx, "copy-a");
        wait(cx, 1_000);
        click(cx, "copy-a");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("alpha"));
        // 2.0 s after the first click, 1.0 s after the second: the first timer has fired.
        wait(cx, 1_000);
        assert!(shows_copied(cx, "copy-a-copied"));
        wait(cx, 400);
        assert!(shows_copied(cx, "copy-a-copied"));
        wait(cx, 200);
        assert!(!shows_copied(cx, "copy-a-copied"));
    }
}
