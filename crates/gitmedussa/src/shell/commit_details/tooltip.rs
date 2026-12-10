//! A one-line tooltip, for a parent's subject and a renamed file's old and new path.

use crate::theme;
use gpui::{
    div, px, AnyView, App, AppContext, Context, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString,
    Styled, Window,
};

struct TextTip(SharedString);

impl Render for TextTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let text = self.0.clone();
        div()
            .debug_selector(move || format!("text-tip: {text}"))
            .max_w(px(480.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(theme::toolbar())
            .border_1()
            .border_color(theme::border())
            .text_size(px(12.))
            .text_color(theme::text())
            .child(self.0.clone())
    }
}

/// The builder `.tooltip(..)` wants, for a tooltip that says `text`.
pub fn text_tip(text: SharedString) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_window, cx| cx.new(|_| TextTip(text.clone())).into()
}
