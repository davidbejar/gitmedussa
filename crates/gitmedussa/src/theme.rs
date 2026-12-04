//! Colours and sizes from the approved design (docs/design/mockup/Main.dc.html), each defined
//! once. Views take their colours from here and never write a literal.

use gpui::{rgb, Rgba};

macro_rules! colours {
    ($($(#[$doc:meta])* $name:ident = $hex:literal;)*) => {
        $(
            $(#[$doc])*
            pub fn $name() -> Rgba {
                rgb($hex)
            }
        )*
    };
}

colours! {
    /// Main window background: the page and tab-strip colour, `#16181d`.
    background = 0x16181d;
    /// Primary text colour, `#e6e8ec`.
    text = 0xe6e8ec;
    /// Secondary text, icons and labels, `#9aa3b2`.
    muted = 0x9aa3b2;
    /// The toolbar and the selected tab, `#20242b`.
    toolbar = 0x20242b;
    /// Lines between regions, `#2e333c`.
    border = 0x2e333c;
    /// The thin line between rows inside a panel, `#262a32`.
    separator = 0x262a32;
    /// The left panel, `#1e2128`.
    left_panel = 0x1e2128;
    /// The centre column (the commit graph's pane), `#1a1d23`.
    centre = 0x1a1d23;
    /// The right panel, `#262a32`.
    right_panel = 0x262a32;
    /// Small count badges and control backgrounds, `#2c313a`.
    chip = 0x2c313a;
    /// The accent colour of the design, `#35d39a`.
    accent = 0x35d39a;
    /// Text on an accent-coloured button, `#0f1420`.
    on_accent = 0x0f1420;
    /// Text input background, `#16181d` in the toolbar and `#1a1d23` in the commit form.
    input = 0x1a1d23;
    /// Text input border in the commit form, `#3a404b`.
    input_border = 0x3a404b;
    /// The commit form's background, `#22262d`.
    form = 0x22262d;
    /// Destructive text such as "Discard all", `#ff8080`.
    danger = 0xff8080;
}

/// How dim a control is that does not work yet (the mockup's disabled buttons use 0.42).
pub const DISABLED_OPACITY: f32 = 0.42;
