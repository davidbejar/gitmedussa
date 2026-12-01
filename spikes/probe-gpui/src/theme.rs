//! Colour tokens and sizes from the approved mockup (`docs/design/mockup/Main.dc.html`).

use gpui::{rgb, Hsla};

pub const WINDOW: u32 = 0x16181d;
pub const GRAPH_BG: u32 = 0x1a1d23;
pub const TOOLBAR: u32 = 0x20242b;
pub const LEFT_PANEL: u32 = 0x1e2128;
pub const RIGHT_PANEL: u32 = 0x262a32;
pub const HAIRLINE: u32 = 0x2e333c;
pub const RAISED: u32 = 0x2c313a;
pub const RAISED_BORDER: u32 = 0x3a404b;
pub const TEXT: u32 = 0xe6e8ec;
pub const TEXT_SOFT: u32 = 0xc3c8d1;
pub const MUTED: u32 = 0x9aa3b2;
pub const ACCENT: u32 = 0x35d39a;
pub const INFO: u32 = 0x4c8dff;
pub const DANGER: u32 = 0xff8080;
pub const ADDED: u32 = 0x4cd964;
pub const MODIFIED: u32 = 0xff9a3d;
pub const HEAD_CHIP_TEXT: u32 = 0x11141a;

// Diff view (from `Diff.dc.html`).
pub const DIFF_ADDED_BG: u32 = 0x17281e;
pub const DIFF_ADDED_GUTTER: u32 = 0x1b3123;
pub const DIFF_REMOVED_BG: u32 = 0x2b1a1e;
pub const DIFF_REMOVED_GUTTER: u32 = 0x361e24;

pub const UI_FONT: &str = "Inter";
pub const MONO_FONT: &str = "JetBrains Mono";

/// Opaque colour from `0xRRGGBB`.
pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Colour from `0xRRGGBB` with an alpha.
pub fn ca(hex: u32, alpha: f32) -> Hsla {
    let mut h: Hsla = rgb(hex).into();
    h.a = alpha;
    h
}
