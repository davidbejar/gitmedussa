//! The About dialog: the card that shows the logo, the name, the version and the link to the
//! repository. The card is an element function; the window (see `main_window::about_slot`) owns
//! what exists while it is open and nothing while it is closed.
//!
//! The pixels it paints are not observable on the test platform (the standing exception for
//! painting); where its parts sit, what they say and what a click on them does are.

use crate::finder::panel_shadows;
use crate::theme;
use gitmedussa_core::PRODUCT_NAME;
use gpui::{
    div, img, px, App, FocusHandle, FontWeight, Image, ImageFormat, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    StyledImage,
};
use std::sync::Arc;

/// The address a click on the link opens. The one place it is written.
pub const REPOSITORY_URL: &str = "https://github.com/davidbejar/gitmedussa";

/// The link's text: the address without the scheme.
pub const REPOSITORY_TEXT: &str = "github.com/davidbejar/gitmedussa";

/// What the card says, for tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutCard {
    /// The product name.
    pub name: &'static str,
    /// The version line, as [`crate::version::version_text`] gives it.
    pub version: String,
    /// The text of the link.
    pub link: &'static str,
}

impl AboutCard {
    /// What the card says now.
    pub(crate) fn current() -> AboutCard {
        AboutCard {
            name: PRODUCT_NAME,
            version: crate::version::version_text(),
            link: REPOSITORY_TEXT,
        }
    }
}

/// The card's width.
const CARD_W: f32 = 320.;
/// The logo's side, in logical pixels. GPUI renders an SVG at twice its own size, so the bitmap
/// is 144 by 144 pixels (83 KB), sharp at 2x and no larger.
pub(crate) const LOGO_SIZE: u32 = 72;
/// The tile the logo sits on: the mark is drawn for the window's background colour, which fills
/// its eyes and the gaps where the snakes cross.
const TILE_SIZE: f32 = 96.;

/// The approved mark, as the logo folder holds it. Embedded as text; not decoded until the dialog
/// is first opened.
const LOGO_SOURCE: &str = include_str!("../../../docs/design/logo/gitmedussa-mark.svg");
/// The size attributes of the source, replaced by [`LOGO_SIZE`].
const LOGO_SOURCE_SIZE: &str = r#"width="512" height="512""#;

/// The logo's SVG as it is rendered: the approved mark with its size set to [`LOGO_SIZE`]
/// (nothing else is changed).
pub(crate) fn logo_svg() -> Vec<u8> {
    LOGO_SOURCE
        .replacen(
            LOGO_SOURCE_SIZE,
            &format!(r#"width="{LOGO_SIZE}" height="{LOGO_SIZE}""#),
            1,
        )
        .into_bytes()
}

/// The logo as GPUI's image. Cheap to make; GPUI decodes it when the card is first drawn, and the
/// window drops the decoded copy when the dialog closes.
pub fn logo_image() -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, logo_svg()))
}

/// Asks the system to open the repository's page in the default browser. The one place that does
/// it; the test platform records the address and opens nothing.
pub(crate) fn open_repository_page(cx: &mut App) {
    cx.open_url(REPOSITORY_URL);
}

/// The card: logo, name, version line and link. `focus` is the handle the window gives the
/// keyboard to, so that Escape reaches the layer around the card.
pub(crate) fn card(
    focus: &FocusHandle,
    logo: Arc<Image>,
    version: SharedString,
) -> impl IntoElement {
    let (git, medussa) = PRODUCT_NAME.split_at(3);
    let tile = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(TILE_SIZE))
        .rounded(px(20.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::background())
        .child(
            img(logo)
                .debug_selector(|| "about-logo".into())
                .size(px(LOGO_SIZE as f32))
                .object_fit(ObjectFit::Contain),
        );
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
        .child(REPOSITORY_TEXT);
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
        .child(tile)
        .child(name)
        .child(
            div()
                .debug_selector(|| "about-version".into())
                .text_size(px(13.))
                .text_color(theme::muted())
                .child(version),
        )
        .child(link)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::SvgRenderer;

    #[test]
    fn the_link_text_is_the_address_without_the_scheme() {
        assert_eq!(REPOSITORY_URL, "https://github.com/davidbejar/gitmedussa");
        assert_eq!(REPOSITORY_TEXT, "github.com/davidbejar/gitmedussa");
        assert_eq!(
            Some(REPOSITORY_TEXT),
            REPOSITORY_URL.strip_prefix("https://")
        );
    }

    /// The approved mark, as the logo folder holds it.
    const SOURCE: &str = include_str!("../../../docs/design/logo/gitmedussa-mark.svg");

    #[test]
    fn the_embedded_logo_is_the_approved_mark_with_only_its_size_changed() {
        let text = String::from_utf8(logo_svg()).expect("text");
        assert_eq!(text.matches(r#"width="72" height="72""#).count(), 1);
        assert_eq!(
            text.replace(r#"width="72" height="72""#, r#"width="512" height="512""#),
            SOURCE
        );
    }

    #[test]
    fn the_logo_renders_in_its_own_colours_at_twice_its_size() {
        let image = logo_image()
            .to_image_data(SvgRenderer::new(Arc::new(())))
            .expect("the logo is a valid SVG");
        let size = image.size(0);
        assert_eq!((i32::from(size.width), i32::from(size.height)), (144, 144));
        let bytes = image.as_bytes(0).expect("one frame");
        let pixel = |x: usize, y: usize| {
            let at = (y * 144 + x) * 4;
            [bytes[at + 2], bytes[at + 1], bytes[at], bytes[at + 3]]
        };
        // Pixels are BGRA; read as RGBA here. The corner is clear, the head is the green of the
        // mark, the middle stem is its violet.
        assert_eq!(pixel(1, 1)[3], 0, "the corner is transparent");
        assert_eq!(
            pixel(72, 114),
            [0x35, 0xd3, 0x9a, 0xff],
            "the head is green"
        );
        assert_eq!(
            pixel(72, 31),
            [0xa5, 0x6b, 0xff, 0xff],
            "the middle snake is violet"
        );
    }
}
