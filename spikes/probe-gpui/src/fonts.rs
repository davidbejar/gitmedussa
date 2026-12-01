//! Fonts and icons embedded in the binary.

use std::borrow::Cow;

use gpui::{App, AssetSource, Result, SharedString};

/// Registers Inter (UI) and JetBrains Mono (SHA and code) with GPUI's text system.
pub fn load_fonts(cx: &App) -> Result<()> {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../fonts/Inter-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/Inter-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/Inter-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/Inter-Bold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/JetBrainsMono-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../fonts/JetBrainsMono-Medium.ttf").as_slice()),
    ];
    cx.text_system().add_fonts(fonts)
}

/// Toolbar icons: stroke paths copied from the mockup, served through GPUI's asset source so
/// `svg()` can rasterise them.
pub struct Icons;

const fn icon(body: &'static str) -> &'static str {
    body
}

fn icon_svg(name: &str) -> Option<&'static str> {
    Some(match name {
        "icons/undo.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/></svg>"#,
        ),
        "icons/redo.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M15 14l5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/></svg>"#,
        ),
        "icons/pull.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v11"/><path d="M7.5 9.5 12 14l4.5-4.5"/><path d="M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/></svg>"#,
        ),
        "icons/push.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 15V4"/><path d="M7.5 8.5 12 4l4.5 4.5"/><path d="M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/></svg>"#,
        ),
        "icons/branch.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="6" cy="5" r="2.2"/><circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="7" r="2.2"/><path d="M6 7.2v9.6"/><path d="M18 9.2c0 5-6 4.4-11.2 8.2"/></svg>"#,
        ),
        "icons/stash.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 13h4.2l1.6 2.6h4.4l1.6-2.6H20v6a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 19z"/><path d="M12 3v7.5"/><path d="M8.8 7.5 12 10.7l3.2-3.2"/></svg>"#,
        ),
        "icons/pop.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 13h4.2l1.6 2.6h4.4l1.6-2.6H20v6a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 19z"/><path d="M12 10.5V3"/><path d="M8.8 6.2 12 3l3.2 3.2"/></svg>"#,
        ),
        "icons/filter.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M4 6h16M7 12h10M10 18h4"/></svg>"#,
        ),
        "icons/local.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 6.5A1.5 1.5 0 0 1 6.5 5h11A1.5 1.5 0 0 1 19 6.5V15H5z"/><path d="M2.5 18.5h19"/></svg>"#,
        ),
        "icons/remote.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 18.5h9.5a4 4 0 0 0 .6-7.95A6 6 0 0 0 6.1 11.4a3.6 3.6 0 0 0 1.4 7.1z"/></svg>"#,
        ),
        "icons/tag.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 12V4.5a1 1 0 0 1 1-1H12l8.5 8.5-8.5 8.5z"/><circle cx="8" cy="8" r="1.3"/></svg>"#,
        ),
        "icons/check.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7"/></svg>"#,
        ),
        "icons/chevron-right.svg" => icon(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>"#,
        ),
        _ => return None,
    })
}

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(icon_svg(path).map(|s| Cow::Borrowed(s.as_bytes())))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok([
            "undo",
            "redo",
            "pull",
            "push",
            "branch",
            "stash",
            "pop",
            "filter",
            "local",
            "remote",
            "tag",
            "check",
            "chevron-right",
        ]
        .iter()
        .map(|n| format!("icons/{n}.svg"))
        .filter(|p| p.starts_with(path))
        .map(SharedString::from)
        .collect())
    }
}
