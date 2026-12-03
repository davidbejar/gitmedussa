#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

//! Component-library trial: one dark window built from the parts of `gpui-component` (GPUI Kit):
//! single-line text input, right-click context menu with a submenu, scrollbar, and a virtualised
//! list of 100,000 trivial rows. Throwaway spike code.

mod bench;

// `bench.rs` is shared with `baseline/`, where `gpui` is a direct dependency.
use gpui_kit as gpui;

use std::rc::Rc;
use std::time::Instant;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::list::{List, ListDelegate, ListItem, ListState};
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::theme::{Theme, ThemeConfig};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, IndexPath};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

actions!(trial, [CopyRow, SortAscending, SortDescending, Refresh]);

const DEFAULT_ROWS: usize = 100_000;

/// A dark palette in the colours of the approved mockup's dark look (approximate: spike only).
const THEME_JSON: &str = r##"{
  "name": "gitMedussa trial dark", "mode": "dark",
  "colors": {
    "background": "#16181d", "foreground": "#e6e8ec", "border": "#2a2e37",
    "panel.background": "#1c1f26", "popover.background": "#1c1f26", "popover.foreground": "#e6e8ec",
    "primary.background": "#35d39a", "primary.foreground": "#0f1115",
    "list.active.background": "#35d39a22", "list.active.border": "#35d39a",
    "list.hover.background": "#ffffff0d", "muted.foreground": "#8b93a1",
    "scrollbar.thumb.background": "#4a5060", "ring": "#35d39a"
  }
}"##;

struct Rows {
    selected: Option<IndexPath>,
    count: usize,
}

impl ListDelegate for Rows {
    type Item = ListItem;

    fn items_count(&self, _section: usize, _cx: &App) -> usize {
        self.count
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        Some(ListItem::new(ix.row).child(format!("Row {}", ix.row)))
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
        cx.notify();
    }
}

/// `--rows N` changes the list length (default 100,000); used to separate the list's cost from the
/// library's fixed cost when measuring.
fn rows_arg() -> usize {
    let mut it = std::env::args();
    while let Some(a) = it.next() {
        if a == "--rows" {
            return it.next().and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_ROWS);
        }
    }
    DEFAULT_ROWS
}

struct Trial {
    input: Entity<InputState>,
    list: Entity<ListState<Rows>>,
    side_scroll: ScrollHandle,
    /// The first-frame hook of the bench: a paint callback in the root, taken by the first render.
    hook: Option<Box<dyn FnOnce(&mut Window, &mut App)>>,
}

impl Trial {
    fn new(
        hook: Option<Box<dyn FnOnce(&mut Window, &mut App)>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Type here"));
        let rows = Rows { selected: None, count: rows_arg() };
        let list = cx.new(|cx| ListState::new(rows, window, cx));
        Self { input, list, side_scroll: ScrollHandle::new(), hook }
    }
}

impl Render for Trial {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hook = self.hook.take();
        let side = div()
            .id("side")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.side_scroll)
            .p_2()
            .children((0..60).map(|i| div().h(px(22.)).child(format!("Side line {i}"))));
        h_flex()
            .relative()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                v_flex()
                    .w(px(260.))
                    .h_full()
                    .gap_2()
                    .p_2()
                    .border_r_1()
                    .border_color(cx.theme().border)
                    .child(Input::new(&self.input))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(side)
                            .child(Scrollbar::vertical(&self.side_scroll)),
                    ),
            )
            .child(
                div()
                    .id("rows")
                    .flex_1()
                    .h_full()
                    // Right-click menu with a submenu (the library's own PopupMenu).
                    .child(List::new(&self.list).size_full())
                    .context_menu(|menu, window, cx| {
                        menu.menu("Copy row", Box::new(CopyRow))
                            .menu("Refresh", Box::new(Refresh))
                            .separator()
                            .submenu("Sort", window, cx, |menu, _, _| {
                                menu.menu("Ascending", Box::new(SortAscending))
                                    .menu("Descending", Box::new(SortDescending))
                            })
                    }),
            )
            .when_some(hook, |this, f| {
                this.child(canvas(|_, _, _| (), move |_, _, w, cx| f(w, cx)).absolute().size_full())
            })
    }
}

fn main() {
    let t0 = Instant::now();
    let bench = bench::Bench::from_args(t0);
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx: &mut App| {
        let dbg = std::env::var_os("TRIAL_DEBUG").is_some();
        let ms = move || t0.elapsed().as_secs_f64() * 1000.0;
        if dbg {
            eprintln!("app running at {:.0} ms", ms());
        }
        gpui_kit::init(cx);
        if dbg {
            eprintln!("gpui_kit::init done at {:.0} ms", ms());
        }
        let config: ThemeConfig = serde_json::from_str(THEME_JSON).expect("theme json");
        let config = Rc::new(config);
        Theme::update(cx, |theme| theme.apply_config(&config));
        if dbg {
            eprintln!("theme applied at {:.0} ms", ms());
        }

        // The hook is armed after `open_window` returns, so that it fires on the first frame driven by
        // the display, not in `open_window`'s own initial draw (as `probe-gpui` does with `start_bench`).
        let bench_on = bench.is_some();
        let hook = bench.map(|b| b.first_frame_hook());
        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(900.), px(600.)), cx)),
            titlebar: Some(TitlebarOptions {
                title: Some("gitMedussa trial: gpui-component".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        if bench_on {
            // As in the probe: an inactive window would be capped at about 30 fps.
            options.inactive_frame_interval = None;
        }
        let (_, view) = gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Trial::new(None, window, cx)))
            .expect("open window");
        if dbg {
            eprintln!("window opened at {:.0} ms", ms());
        }
        view.update(cx, |trial, cx| {
            trial.hook = hook;
            cx.notify();
        });
        cx.activate(true);
    });
}
