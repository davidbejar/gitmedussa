//! The About dialog: the card that shows the logo, the name, the version and the link to the
//! repository.

use gpui::{Image, ImageFormat};
use std::sync::Arc;

/// The address a click on the link opens.
pub const REPOSITORY_URL: &str = "https://github.com/davidbejar/gitmedussa";

/// What the card says, for tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutCard {
    /// The product name.
    pub name: &'static str,
    /// The version line.
    pub version: String,
    /// The text of the link.
    pub link: &'static str,
}

/// The logo as GPUI's image.
pub fn logo_image() -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, Vec::new()))
}

/// The logo's SVG text as it is rendered.
pub(crate) fn logo_svg() -> Vec<u8> {
    Vec::new()
}

/// The link's text: the address without the scheme.
pub const REPOSITORY_TEXT: &str = "";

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
        assert_eq!(pixel(72, 114), [0x35, 0xd3, 0x9a, 0xff], "the head is green");
        assert_eq!(pixel(72, 60), [0xa5, 0x6b, 0xff, 0xff], "the middle snake is violet");
    }
}
