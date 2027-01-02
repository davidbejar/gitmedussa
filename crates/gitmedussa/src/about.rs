//! The About dialog: the card that shows the logo, the name, the version, the link to the
//! repository and the link to the third-party notices. The card is an element function; the window (see `main_window::about_slot`) owns
//! what exists while it is open and nothing while it is closed. The logo is painted as paths (see
//! [`crate::logo`]).
//!
//! The pixels it paints are not observable on the test platform (the standing exception for
//! painting); where its parts sit, what they say and what a click on them does are.

use crate::finder::panel_shadows;
use crate::logo;
use crate::theme;
use crate::third_party;
use gitmedussa_core::PRODUCT_NAME;
use gpui::{
    App, FocusHandle, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

/// The address a click on the link opens. The one place it is written.
pub const REPOSITORY_URL: &str = "https://github.com/davidbejar/gitmedussa";

/// The link's text: the address without the scheme.
pub const REPOSITORY_TEXT: &str = "github.com/davidbejar/gitmedussa";

/// The line of the notices when there is a file to open, and when there is none.
const NOTICES_TEXT: &str = "Third-party notices";
const NOTICES_MISSING_TEXT: &str = "Third-party notices (not in this build)";

/// What the card says. Made once when the dialog opens, kept while it is open, drawn by [`card`]
/// and returned by `MainView::about_card`, so a test reads what is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutCard {
    /// The product name.
    pub name: SharedString,
    /// The version line, as [`crate::version::version_text`] gives it.
    pub version: SharedString,
    /// The text of the link.
    pub link: SharedString,
    /// The third-party notices file, when there is one to open.
    pub notices: Option<std::path::PathBuf>,
    /// What the line of the third-party notices says.
    pub notices_text: SharedString,
}

impl AboutCard {
    /// What the card says now.
    pub(crate) fn current(cx: &App) -> AboutCard {
        let notices = third_party::find(cx);
        let notices_text = if notices.is_some() {
            NOTICES_TEXT
        } else {
            NOTICES_MISSING_TEXT
        };
        AboutCard {
            name: SharedString::new_static(PRODUCT_NAME),
            version: crate::version::version_text().into(),
            link: SharedString::new_static(REPOSITORY_TEXT),
            notices,
            notices_text: SharedString::new_static(notices_text),
        }
    }
}

/// The card's width.
const CARD_W: f32 = 320.;
/// The logo's side, in logical pixels.
const LOGO_SIZE: f32 = 84.;

/// Asks the system to open the repository's page in the default browser. The one place that does
/// it; the test platform records the address and opens nothing.
pub(crate) fn open_repository_page(cx: &mut App) {
    cx.open_url(REPOSITORY_URL);
}

/// The line of the third-party notices: a link while there is a file, else plain text that does
/// nothing.
fn notices_line(says: &AboutCard) -> impl IntoElement + use<> {
    let line = div()
        .id("about-notices")
        .debug_selector(|| "about-notices".into())
        .text_size(px(13.))
        .child(says.notices_text.clone());
    match says.notices.clone() {
        Some(path) => line
            .cursor_pointer()
            .text_color(theme::link())
            .hover(|style| style.underline())
            .on_click(move |_, _, cx| third_party::open(&path, cx)),
        None => line.text_color(theme::muted()),
    }
}

/// The card: logo, name, version line and links. `focus` is the handle the window gives the
/// keyboard to, so that Escape reaches the layer around the card.
pub(crate) fn card(focus: &FocusHandle, says: &AboutCard) -> impl IntoElement {
    let (git, medussa) = says.name.split_at(3);
    let (git, medussa) = (git.to_string(), medussa.to_string());
    // The mark's eyes and the gaps where its snakes cross take the colour of the card.
    let logo = div()
        .debug_selector(|| "about-logo".into())
        .flex_none()
        .child(logo::mark(LOGO_SIZE, theme::right_panel()));
    let name = div()
        .debug_selector(|| "about-name".into())
        .flex()
        .text_size(px(24.))
        .line_height(px(30.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(div().text_color(theme::accent()).child(git))
        .child(div().text_color(theme::text()).child(medussa));
    let link = div()
        .id("about-link")
        .debug_selector(|| "about-link".into())
        .cursor_pointer()
        .text_size(px(13.))
        .text_color(theme::link())
        .hover(|style| style.underline())
        .on_click(|_, _, cx| open_repository_page(cx))
        .child(says.link.clone());
    div()
        .id("about-card")
        .debug_selector(|| "about-card".into())
        .track_focus(focus)
        .occlude()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.))
        .w(px(CARD_W))
        .px(px(28.))
        .py(px(28.))
        .rounded(px(12.))
        .border_1()
        .border_color(theme::input_border())
        .bg(theme::right_panel())
        .shadow(panel_shadows())
        .child(logo)
        .child(name)
        .child(
            div()
                .debug_selector(|| "about-version".into())
                .text_size(px(13.))
                .text_color(theme::muted())
                .child(says.version.clone()),
        )
        .child(link)
        .child(notices_line(says))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_text_is_the_address_without_the_scheme() {
        assert_eq!(REPOSITORY_URL, "https://github.com/davidbejar/gitmedussa");
        assert_eq!(REPOSITORY_TEXT, "github.com/davidbejar/gitmedussa");
        assert_eq!(
            Some(REPOSITORY_TEXT),
            REPOSITORY_URL.strip_prefix("https://")
        );
    }
}
