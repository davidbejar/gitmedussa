# Where to read in the pinned GPUI

Root: `~/.cargo/git/checkouts/zed-*/0b8d056*/crates/gpui/` (written `gpui:` in the rules). The whole
Zed repository is there; `crates/gpui` is the toolkit, `crates/gpui_platform` picks the OS backend,
`crates/gpui_macos` and `crates/gpui_windows` are the backends, `crates/scheduler` is the task
scheduler under both the real and the test executor.

## Documents (short; read all four)

| File | What it gives |
|---|---|
| `gpui:src/_ownership_and_data_flow.rs` | entities, handles, `update`, `notify`, `observe`, `subscribe`, `emit`; the best introduction |
| `gpui:docs/contexts.md` | which `cx` type is which (`App`, `Context<T>`, `AsyncApp`, `TestAppContext`, `Window`) |
| `gpui:docs/key_dispatch.md` | actions, key contexts, keymap; snippets for `on_action` are out of date (rule K7) |
| `zed:AGENTS.md#GPUI` | Zed's own summary of contexts, entities, concurrency and test timers (its Rust style rules are Zed's, not ours) |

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
clone Zed at the pin somewhere else and run `cargo run -p gpui --example uniform_list` there. Copy
ideas, not files: the examples are Apache-2.0 (see I1).

## Source files, by task

| Task | Read |
|---|---|
| start-up, `App`, windows | `gpui:src/app.rs` (`Application`, `open_window` and its task, `open_window_sync`, `spawn`, `defer`), `gpui:src/window.rs`, `gpuiplat:src/gpui_platform.rs` |
| entity and context methods | `gpui:src/app/context.rs`, `gpui:src/app/entity_map.rs`, `gpui:src/subscription.rs` |
| elements and styling | `gpui:src/elements/div.rs` (the big one: handlers, hover, drag, focus), `gpui:src/styled.rs`, `gpuimacros:src/styles.rs`, `gpui:src/style.rs` |
| lists | `gpui:src/elements/uniform_list.rs`, `gpui:src/elements/list.rs` |
| painting | `gpui:src/elements/canvas.rs`, `gpui:src/path_builder.rs`, `gpui:src/window.rs` (`paint_quad`, `paint_path`, `with_content_mask`), `gpui:src/scene.rs` |
| floating layers | `gpui:src/elements/deferred.rs`, `gpui:src/elements/anchored.rs` |
| pixel snapping | the comment block "Pixel snapping" in `gpui:src/taffy.rs`, `layout_bounds` and `snap_bounds` in `gpui:src/window.rs`, the rounding helpers in `gpui:src/util.rs` |
| hit-testing, hover, cursor, pointer capture | `Hitbox`, `insert_hitbox`, `on_mouse_event`, `set_cursor_style`, `dispatch_mouse_event` in `gpui:src/window.rs`; `paint_mouse_listeners` in `gpui:src/elements/div.rs` |
| scrolling and scroll handles | `ScrollHandle` and `clamp_scroll_position` in `gpui:src/elements/div.rs`, `UniformListScrollHandle` in `gpui:src/elements/uniform_list.rs`; Zed's own scrollbar at `zed:crates/ui/src/components/scrollbar.rs` (read, do not depend on it) |
| background executor per platform | `crates/gpui_apple/src/dispatcher.rs`, `crates/gpui_windows/src/dispatcher.rs` |
| folder picker, application menus | `prompt_for_paths` and `set_menus` in `gpui:src/app.rs`, `gpui:src/platform/app_menu.rs`, `prompt_for_paths` and `set_menus` in `macos:src/platform.rs` and `windows:src/platform.rs`, `gpui:examples/set_menus.rs` |
| text | `gpui:src/text_system.rs`, `gpui:src/elements/text.rs`, `gpui:src/input.rs` |
| keys and focus | `gpui:src/action.rs`, `gpui:src/keymap/`, `gpui:src/key_dispatch.rs`, `gpui:src/platform/keystroke.rs` |
| async | `gpui:src/executor.rs`, `scheduler:src/executor.rs` (`Task`) |
| tests | `gpui:src/app/test_context.rs`, `gpui:src/app/test_app.rs` (newer, simpler `TestApp`), `gpui:src/test.rs`, `gpui:src/seeds.rs`, `gpuimacros:src/test.rs` |
| macOS window behaviour | `macos:src/window.rs` |
| Windows window behaviour and renderer | `windows:src/window.rs`, `windows:src/directx_renderer.rs`, `windows:src/util.rs` |

## Reading the pin against the probe

`spikes/probe-gpui/` is a working app on this exact pin. When the source and the probe seem to
disagree, the probe may predate a refinement: `verification-log.md` lists the places where
the probe's notes were corrected by the source.
