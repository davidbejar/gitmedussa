//! Colours from the approved design (docs/design/mockup/Main.dc.html), each defined once.

use gpui::{rgb, Rgba};

/// Main window background: the page and tab-strip colour, `#16181d`.
pub fn background() -> Rgba {
    rgb(0x16181d)
}

/// Primary text colour, `#e6e8ec`.
pub fn text() -> Rgba {
    rgb(0xe6e8ec)
}
