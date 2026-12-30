# Where to read in the pinned GPUI

Root: `~/.cargo/git/checkouts/gpui-*/8033604*/` (written `gpuirepo:` in the rules); its `crates/gpui/`
is the toolkit (written `gpui:`). `crates/gpui_platform` picks the OS backend,
`crates/gpui_platform_macos` and `crates/gpui_platform_windows` are the backends,
`crates/gpui_platform_apple` is what macOS and iOS share, `crates/gpui_renderer_metal` and
`crates/gpui_renderer_d3d11` draw, `crates/gpui_scheduler` is the task scheduler under both the real
and the test executor. A `zed-*` folder beside it is an older pin with other crate names.

## Documents (short; read these before the source)

All in `docs/src/concepts/` of the root, written for the pin.

| File | What it gives |
|---|---|
| `entities.md` | entities, handles, `update`, `notify`, `observe`, `subscribe`, `emit`; the best introduction |
| `contexts.md` | which `cx` type is which (`App`, `Context<T>`, `AsyncApp`, `Window`) |
| `actions.md`, `focus.md` | actions, key contexts, which binding wins, capture and bubble, the focus path |
| `async.md` | foreground and background tasks, dropping a task, timers |
| `views-elements.md` | views, elements, `render` |
| `testing.md` | test contexts, simulated input, delivering frames, seeds |

Two more: `gpuirepo:AGENTS.md#traps that past changes fell into` (for people who change GPUI itself; its
style rules are theirs, not ours) and `release_notes/` (one file per change since 0.3.0, sorted into
`breaking`, `changed`, `fixed`, `added`: the first place to look when the pin moves, but check each
claim in the source).

## Examples in `gpui:examples/` (current, small, compile against the pin)

| Example | Read it for |
|---|---|
| `hello_world.rs` | the smallest app |
| `uniform_list.rs` | the virtual list used for the 100,000 rows |
| `list_example.rs` | `ListState` for variable-height rows, `.measure_all()` |
| `drag_drop.rs` | `on_drag`, `on_drop`, typed payloads |
| `popover.rs` | `deferred` and `anchored` floating layers (menus) |
| `painting.rs` | `canvas`, `PathBuilder`, custom paths |
| `input.rs` | the text input the probe was adapted from (Apache-2.0) |
| `view_example/` | a newer way to compose an input from an `Editor` entity, with `example_tests.rs` |
| `testing.rs` | `#[gpui::test]`: windows, actions, async, `allow_parking`, random interleavings |
| `scrollable.rs`, `tab_stop.rs`, `focus_visible.rs`, `set_menus.rs`, `window.rs`, `text.rs`, `text_layout.rs` | scrolling, tab order, focus ring, application menus, window options, text |

Read them in cargo's checkout but do not build there (it is cargo's shared cache). To run one,
clone the GPUI repository at the pin somewhere else and run
`cargo run --manifest-path crates/gpui/Cargo.toml --example uniform_list` there. Copy
ideas, not files: the examples are Apache-2.0 (see I1).

## Source files, by task

| Task | Read |
|---|---|
| start-up, `App`, windows | `gpui:src/app.rs` (`Application`, `open_window` and its task, `open_window_sync`, `spawn`, `defer`), `gpui:src/window.rs`, `gpuiplat:src/gpui_platform.rs` |
| the application while it quits or is borrowed | `gpui:src/app/cell.rs` (`AppAccessError`), `gpui:src/app/async_context.rs` |
| entity and context methods | `gpui:src/app/context.rs`, `gpui:src/app/entity_map.rs`, `gpui:src/subscription.rs` |
| elements and styling | `gpui:src/elements/interactivity.rs` (the big one, until the 2026-12-29 pin part of `div.rs`: handlers, hover, drag, focus, scroll handles), `gpui:src/elements/div.rs`, `gpui:src/styled.rs`, `gpuimacros:src/styles.rs`, `gpui:src/style.rs` |
| tooltips | `gpui:src/elements/interactivity/tooltip.rs` |
| cached views | `gpui:src/view.rs`, `gpui:src/window/replay.rs` (what makes a cached view draw again) |
| lists | `gpui:src/elements/uniform_list.rs`, `gpui:src/elements/list.rs` |
| painting | `gpui:src/elements/canvas.rs`, `gpui:src/path.rs` (`PathBuilder`), `gpui:src/window.rs` (`paint_quad`, `paint_path`, `with_content_mask`), `gpui:src/scene.rs` |
| floating layers | `gpui:src/elements/deferred.rs`, `gpui:src/elements/anchored.rs` |
| pixel snapping | the comment block "Pixel snapping" in `gpui:src/taffy.rs`, `layout_bounds` and `snap_bounds` in `gpui:src/window.rs`, the rounding helpers in `gpui:src/util.rs` |
| hit-testing, hover, cursor, pointer capture | `Hitbox`, `insert_hitbox`, `on_mouse_event`, `set_cursor_style`, `dispatch_mouse_event` in `gpui:src/window.rs`, `gpui:src/window/pointer.rs`; `paint_mouse_listeners` in `gpui:src/elements/interactivity.rs` |
| drags inside the app | `gpui:src/app/drag.rs` |
| scrolling and scroll handles | `ScrollHandle` and `clamp_scroll_position` in `gpui:src/elements/interactivity.rs`, `UniformListScrollHandle` in `gpui:src/elements/uniform_list.rs`; the product's own scrollbar in `crates/gitmedussa/src/graph/scrollbar.rs` and `scrollbar_view.rs` |
| background executor per platform | `apple:src/dispatcher.rs`, `windows:src/dispatcher.rs` |
| folder picker, application menus | `prompt_for_paths` and `set_menus` in `gpui:src/app.rs`, `gpui:src/platform/app_menu.rs`, `prompt_for_paths` and `install_menus` in `macos:src/platform.rs`, `windows:src/dialog.rs`, `gpui:examples/set_menus.rs` |
| text | `gpui:src/text_system.rs`, `gpui:src/elements/text.rs`, `gpui:src/input.rs` |
| keys and focus | `gpui:src/action.rs`, `gpui:src/keymap/`, `gpui:src/key_dispatch.rs`, `gpui:src/window/focus.rs`, `gpui:src/window/dispatch.rs`, `gpui:src/platform/keystroke.rs` |
| async | `gpui:src/executor.rs`, `scheduler:src/executor.rs` (`Task`) |
| tests | `gpui:src/app/test_context.rs`, `gpui:src/app/test_input.rs`, `gpui:src/platform/test/` (`TestPlatform`, `TestWindow` and their `simulation.rs`), `gpui:src/test.rs`, `gpui:src/seeds.rs`, `gpuimacros:src/test.rs`, `scheduler:src/test_scheduler.rs` |
| macOS window behaviour | `macos:src/window.rs`, `macos:src/drawable_request.rs` (when a frame is presented later) |
| Windows window behaviour and renderer | `windows:src/window.rs`, `windows:src/window/events.rs`, `windows:src/util.rs`, `direct:src/directx_renderer.rs` |

## Reading the pin against the probe

`spikes/probe-gpui/` is a working app on an older GPUI (Zed commit `7ac54b3`) and does not compile
against this pin. A `probe:` citation shows that an idea worked in a real application; what the call
looks like today is what the `gpui:` citation beside it says. The product under `crates/gitmedussa` is
the better example of code for the pin. `verification-log.md` lists the places where the probe's notes
were corrected by the source.
