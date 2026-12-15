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
    /// An added file or line, `#4cd964`.
    added = 0x4cd964;
    /// A modified file, `#ff9a3d`.
    modified = 0xff9a3d;
    /// A deleted file or removed line, `#ff5d5d`.
    deleted = 0xff5d5d;
    /// A renamed file, `#4c8dff`.
    renamed = 0x4c8dff;
    /// A parent id that can be clicked, `#8fb3ff`.
    link = 0x8fb3ff;
    /// The body of a commit message, `#c3c8d1`.
    body = 0xc3c8d1;
    /// Text on a chip filled with a lane colour (the checked-out branch), `#11141a`.
    on_lane = 0x11141a;
    /// The diff view's file header and its option bar, `#1e2128` (docs/design/mockup/Diff.dc.html).
    diff_header = 0x1e2128;
    /// The strip of a hunk header in the diff, `#20242b`.
    diff_hunk_header = 0x20242b;
    /// The background of a removed line, `#2b1a1e`.
    diff_removed = 0x2b1a1e;
    /// The line-number gutter of a removed line, `#361e24`.
    diff_removed_gutter = 0x361e24;
    /// The background of an added line, `#17281e`.
    diff_added = 0x17281e;
    /// The line-number gutter of an added line, `#1b3123`.
    diff_added_gutter = 0x1b3123;
    /// The background of a changed row of the inline layout, `#1e2129`.
    diff_changed = 0x1e2129;
    /// The line-number gutter of a changed row of the inline layout, `#242833`.
    diff_changed_gutter = 0x242833;
    /// The marked words of a removed line, `#5a2630`.
    diff_word_removed = 0x5a2630;
    /// The marked words of an added line, `#1f4f33`.
    diff_word_added = 0x1f4f33;
    /// The status mark of a modified file and, in the inline layout, of a changed line, `#ff9a3d`.
    diff_changed_mark = 0xff9a3d;
    /// The mark and the line count of added lines, `#4cd964`.
    diff_added_mark = 0x4cd964;
    /// The stripes of the empty side of a split row, `#1e2127` (the mockup's hatch).
    diff_hatch_stripe = 0x1e2127;
    /// The ground between the stripes of the empty side of a split row, `#1a1d23`.
    diff_hatch_ground = 0x1a1d23;
    /// The border of an error box, `#5a2630`.
    error_border = 0x5a2630;
    /// The strip that says a commit renamed or copied the file, `#1b2333`
    /// (docs/design/mockup/History.dc.html).
    rename_banner = 0x1b2333;
    /// The text of that strip, `#c3d4ff`.
    rename_banner_text = 0xc3d4ff;
    /// One of the two backgrounds the runs of the blame alternate between, `#1d2026`.
    blame_odd = 0x1d2026;
    /// The other, `#1a1d23`.
    blame_even = 0x1a1d23;
    /// The lines of the commit that is selected in the list, `#1c2a2b`.
    blame_selected = 0x1c2a2b;
    /// The run under the pointer, `#242830`.
    blame_hot = 0x242830;
}

/// The dimming layer over the window behind an overlay, `rgba(8, 10, 14, 0.62)`.
pub fn scrim() -> Rgba {
    gpui::rgba(0x080a0e9e)
}

/// `colour` with transparency `alpha` (0 clear, 1 solid).
pub fn with_alpha(colour: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..colour }
}

/// The fill of the row a pop-up menu is about, the accent at 0.14 (the mockup's `fileRow` target).
pub fn target_fill() -> Rgba {
    with_alpha(accent(), 0.14)
}

/// The ring round the row a pop-up menu is about, the accent at 0.7 (the mockup's `fileRow`
/// target: an inset ring of 1 px).
pub fn target_ring() -> Rgba {
    with_alpha(accent(), 0.7)
}

/// How dim a control is that does not work yet (the mockup's disabled buttons use 0.42).
pub const DISABLED_OPACITY: f32 = 0.42;

/// The eight lane colours of the commit graph, from the mockup, by colour index.
pub const LANE_PALETTE: [u32; 8] = [
    0x2bc4e0, 0x4c8dff, 0xa56bff, 0xf062b5, 0xff5d5d, 0xff9a3d, 0xf2c94c, 0x4cd964,
];

/// The colour of lane colour index `index` as the layout gives it: reduced modulo the palette.
pub fn lane_color(index: u8) -> Rgba {
    rgb(LANE_PALETTE[usize::from(index) % LANE_PALETTE.len()])
}

/// The colour of lane colour index `index`, as `0xRRGGBB`.
pub fn lane_rgb(index: u8) -> u32 {
    LANE_PALETTE[usize::from(index) % LANE_PALETTE.len()]
}

/// The colours of the author avatars, by the number a name hashes to: the mockup's six author
/// colours and four more of the same depth, all dark enough for white initials.
pub const AVATAR_PALETTE: [u32; 10] = [
    0x4f46a8, 0x36639f, 0xa63d5f, 0x2b7566, 0x995317, 0x7a4a9e, 0x2f7a8c, 0x8a3f3f, 0x5f7a2e,
    0x6b5b95,
];

/// The monospace family of the system (SHA columns, commands).
#[cfg(target_os = "macos")]
pub const MONO: &str = "Menlo";
/// The monospace family of the system (SHA columns, commands).
#[cfg(not(target_os = "macos"))]
pub const MONO: &str = "Consolas";

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::LANE_COLORS;

    #[test]
    fn the_colours_of_the_commit_details_are_the_mockups() {
        assert_eq!(added(), rgb(0x4cd964));
        assert_eq!(modified(), rgb(0xff9a3d));
        assert_eq!(deleted(), rgb(0xff5d5d));
        assert_eq!(renamed(), rgb(0x4c8dff));
        assert_eq!(link(), rgb(0x8fb3ff));
        assert_eq!(body(), rgb(0xc3c8d1));
    }

    #[test]
    fn the_palette_has_a_colour_for_every_lane_colour_the_layout_uses() {
        assert!(LANE_PALETTE.len() >= usize::from(LANE_COLORS));
    }

    #[test]
    fn a_lane_colour_index_picks_the_palette_entry_and_wraps_around() {
        assert_eq!(lane_color(0), rgb(0x2bc4e0));
        assert_eq!(lane_color(7), rgb(0x4cd964));
        assert_eq!(lane_color(8), lane_color(0));
        assert_eq!(lane_color(255), lane_color(255 % 8));
    }

    #[test]
    fn the_eight_lane_colours_differ() {
        let mut seen = std::collections::HashSet::new();
        for colour in LANE_PALETTE {
            assert!(seen.insert(colour));
        }
    }

    #[test]
    fn text_on_a_lane_coloured_chip_is_the_dark_background_tone() {
        assert_eq!(on_lane(), rgb(0x11141a));
    }

    #[test]
    fn the_avatar_palette_has_ten_distinct_colours_dark_enough_for_white_initials() {
        let mut seen = std::collections::HashSet::new();
        for colour in AVATAR_PALETTE {
            assert!(seen.insert(colour), "{colour:x} repeats");
            let (r, g, b) = ((colour >> 16) & 255, (colour >> 8) & 255, colour & 255);
            assert!(
                r.max(g).max(b) <= 0xa8,
                "{colour:x} is too light for white text"
            );
            assert!(colour != 0);
        }
    }
}
