# The test-first pattern for GPUI behaviour

How gitMedussa tests views and interactions, taken from the probe's two test files. Read the
`gpui-test` skill first for seeds, iterations and parking failures. Citations are checked by
`../check-citations.py`.

## What the harness is

`#[gpui::test]` plus `TestAppContext` runs GPUI on `TestPlatform`: no window server, no GPU, a test
text system. The real element tree, layout, hit-testing, hover, drag threshold, drop dispatch,
key-binding resolution and actions all run, and a test takes 0.06 to 0.12 s. It does not cover
real OS input, real rendering, real fonts, or the OS file drop
(`probe:NOTES.md#What it does not cover`). It ran on macOS and on Windows x64 and ARM64 hosted
runners (`probe:NOTES.md#So GPUI's`).

## Cargo set-up

```toml
[dependencies]
gpui = { git = "https://github.com/zed-industries/gpui", rev = "8033604e6b36262fd4548998ff5d0091d824ff37", default-features = false }

[dev-dependencies]
gpui = { git = "https://github.com/zed-industries/gpui", rev = "8033604e6b36262fd4548998ff5d0091d824ff37", default-features = false, features = ["test-support"] }
# plus `rand` if a test takes a `StdRng` parameter
```

(The product writes the address once, in the workspace manifest.) Proof:
`repo:crates/gitmedussa/Cargo.toml#features = ["test-support"]`. Run plain `cargo test` (debug): `debug_bounds`
needs `debug_assertions` and `test-support` (`gpui:src/elements/interactivity.rs#Selectors are only recorded in debug builds`).

## Make the view testable (part of the design, not an afterthought)

- Build the view from plain data in its constructor (`ProbeView::new(snapshot, window, cx)`), so a test
  makes the data in memory; no fixture files. Proof: `probe:tests/drag_drop.rs#Snapshot::from_records`.
- Add small read-only accessors the test can call (`selected()`, `context_menu_open()`,
  `drop_menu_rows()`), kept in the view's own `impl`. Proof: `probe:tests/interactions.rs#v.selected()`.
- Tag every element a test must hit with `.debug_selector(|| format!("row-{idx}"))`. Proof:
  `probe:src/app.rs#.debug_selector(|| format!("row-{idx}"))`.
- Expose `bind_keys(cx)` from the module that owns the actions and call it in the test. Proof:
  `probe:tests/drag_drop.rs#probe_gpui::app::bind_keys(cx)`.

## The shape of a test

With the product's window context (SKILL.md X9), which every window test of the product uses:

```rust
#[path = "common/visual.rs"]
mod visual;

use crate::visual::AddVisualWindow as _;

#[gpui::test]
fn dragging_a_row_onto_another_opens_the_drop_menu(cx: &mut TestAppContext) {
    cx.update(|cx| { my_app::bind_keys(cx); });                       // key bindings
    let data = test_data();                                            // built in memory
    let (view, cx) = cx.add_visual_window(|window, cx| MyView::new(data, window, cx));

    let a = cx.debug_bounds("row-2").expect("row 2 was laid out").center();
    let b = cx.debug_bounds("row-5").expect("row 5 was laid out").center();
    let none = Modifiers::none();
    cx.simulate_mouse_down(a, MouseButton::Left, none);
    cx.simulate_mouse_move(a + point(px(0.), px(6.)), MouseButton::Left, none); // past the 2 px threshold
    cx.simulate_mouse_move(b, MouseButton::Left, none);
    cx.simulate_mouse_up(b, MouseButton::Left, none);

    view.read_with(cx, |v, _| assert_eq!(v.drop_menu_rows(), Some((2, 5))));
    cx.simulate_keystrokes("escape");
    view.read_with(cx, |v, _| assert_eq!(v.drop_menu_rows(), None));
}
```

(The behaviour is the one of `probe:tests/drag_drop.rs#dragging_a_row_onto_another_opens_the_drop_menu_and_escape_closes_it`;
the probe itself is written for an older GPUI. This listing was not compiled as it stands.)
`add_visual_window` opens the window, runs the ready tasks, draws until nothing is dirty and gives a
context that acts as window and app. Proof: `repo:crates/gitmedussa/tests/common/visual.rs#fn add_visual_window`;
`tests/overlay_layer.rs` is a short example.

With GPUI's own context the same test begins `let (view, mut cx) = cx.add_window_view(..)`, passes
`&cx` or `&mut cx` where a context is wanted, and says itself when a frame comes:

```rust
let (view, mut cx) = cx.add_window_view(|window, cx| MyView::new(data, window, cx)); // drawn once
view.update(&mut cx, |v, cx| { v.select(3); cx.notify(); });
cx.run_frame();                                                        // now it is laid out again
let row = cx.debug_bounds("row-3");
```

Proof: `gpui:src/app/test_context.rs#Deliver one display tick to each scheduled window in this app.`,
`gpui:examples/view_example/example_tests.rs#mut cx) = cx.add_window_view`.

## What draws, and what does not

| Call | GPUI's `VisualTestContext` | The product's (X9) |
|---|---|---|
| opening a window | draws once | draws until clean |
| `update(..)`, `view.update(cx, ..)` | draws nothing | draws what became dirty |
| `run_until_parked()` | runs tasks, draws nothing | draws, then runs the tasks one by one and draws after each |
| `advance_clock(d)`, `tick()` | runs tasks, draws nothing | then draws |
| `simulate_event`, the mouse calls | first deliver a frame the window asked for, then the event, then tasks; what the event changed is not drawn | the same, then draws once for all of it |
| `simulate_keystrokes`, `simulate_input` | each press and each release first draws a dirty window (no frame callbacks), so what a press changed is drawn before its release; then tasks; what the last release and the tasks changed is not drawn | the same, then draws that too |
| `dispatch_action` | first draws a dirty window (no frame callbacks), then the action, then tasks; what the action changed is not drawn | the same, then draws once for all of it |
| `run_frame()` | one tick for each window that asked: `on_next_frame` callbacks, draw, present; no tasks | the same (GPUI's own, reached through `Deref`) |

Use GPUI's context with `run_frame()` for a test about frames: how many are drawn, what waits for one,
`on_next_frame`. The product's `tests/window_opened.rs` is an example. The product's context is new with
the 2026-12-29 pin.

## Opening the product's window in a test

The test context's `add_window` and `add_window_view` open synchronously and run no task. The product's
`open_main_window*` go through `App::open_window`, which returns a `Task`: the window exists only
once that task has run (SKILL.md S3). Tests open it with `open_now` (`tests/common/mod.rs`, and a
twin in the crate's `bench::test_support` for the unit tests):

```rust
let window = common::open_now(cx, |cx| open_main_window_with_loader(start, first, loader, cx));
let view = window.root(cx).expect("the window is open");
let cx = VisualTestContext::from_window(window.into(), cx).into_mut(); // the product's (X9)
```

`into_mut` draws what is dirty, so read "only the open's own draw" before it.

`open_now` runs one scheduler tick and asserts that it ran the open. The window has been built and
drawn once and the open's effects are flushed; no other task has run. That is the moment the old
synchronous open returned at, so a test can still read the first drawn frame and see what "only the
open's own draw" leaves. If the test still has work queued (one context's foreground tasks run in
order, so that work would go first), `open_now` fails: let that work finish before opening, as
`tests/diff_wiring.rs` does for its second window. Do not use `run_until_parked` to wait for the
open when the test needs that moment: it also runs everything the open started. Do not drop the
task before it ran: that cancels the open. Proof: `repo:crates/gitmedussa/tests/common/mod.rs#pub fn open_now`,
`scheduler:src/test_scheduler.rs#only the first task from each session`, `gpui:src/app/test_context.rs#Run one task, returning whether there was work to do.`.

Effects of the open are flushed inside its task, before the test's next `cx.update`. A test that
must see a notify from the open itself observes the view type before opening
(`cx.observe_new::<GraphView>(..)`), as `tests/graph_layout.rs` does.

## Input recipes (each proven in the probe, on the older GPUI; the calls are the same at this pin)

| Interaction | Calls | Proof |
|---|---|---|
| click | `simulate_click(point, Modifiers::none())` | `probe:tests/interactions.rs#simulate_click` |
| right click | `simulate_mouse_down(.., MouseButton::Right, ..)` then `simulate_mouse_up` | `probe:tests/interactions.rs#MouseButton::Right` |
| hover | `simulate_mouse_move(point, None, mods)` (second argument is the pressed button); the first one also makes the window hovered and redraws it whole; `simulate_event(MouseExitEvent{..})` leaves | `probe:tests/interactions.rs#simulate_mouse_move(reset, None` |
| keys | `simulate_keystrokes("down down up")`, space-separated, GPUI names (`escape`, `pagedown`); each is pressed and released, so `enter` and `space` click a focused element with `on_click` | `probe:tests/interactions.rs#simulate_keystrokes("home pagedown")` |
| typing | click the input to focus it, then `simulate_input("feat")` | `probe:tests/interactions.rs#simulate_input("feat")` |
| drag | down, a move over 2 px, a move to the target, up | `probe:tests/drag_drop.rs#simulate_mouse_up` |
| OS file drop | `simulate_event(FileDropEvent::Entered{..})`, `Pending`, `Submit` | `probe:tests/interactions.rs#FileDropEvent` |
| scroll into view | `run_until_parked()` then `debug_bounds("row-199").is_some()` | `probe:tests/interactions.rs#End scrolls the last row into view` |

## Test-first steps for a behaviour

1. Write the accessor and the behaviour method as **stubs** that compile and return the "nothing
   happened" value (`None`, `false`).
2. Write the test. Run it. It must **fail on the assertion** (the probe's failure was
   `assertion left == right failed: drop menu opens with source A and target B, left: None, right:
   Some((2, 5))`), not on a compile error or a missing selector: if `debug_bounds` panics with
   "row 2 was laid out", the selector or the layout is wrong, which is a different red.
3. Commit the red state (message says so), implement the smallest change, run the same unchanged
   test green, refactor with it green.
4. A test written after the code (the probe's `interactions.rs`) is allowed in a spike only. In the
   product it is not.

## Traps

- A test that finds no element: the element is outside the window, the selector is missing, or the
  build is not debug with `test-support`.
- Hover and drag tests need real mouse moves; setting view state directly proves nothing about the
  event handling. A hover-handler bug in the probe's submenu was found only because a test moved the
  pointer (`probe:NOTES.md#A new headless test found a real bug`).
- Time: `cx.advance_clock(d)` moves the clock and runs what its timers wake; `run_until_parked()` first
  if the task that starts the timer has not run yet. The same method on `cx.executor()` is deprecated.
- A stale layout: with GPUI's own context nothing is drawn after an update until a frame is delivered,
  and `debug_bounds` and `painted_quads()` answer from the last drawn one.
- `painted_quads()` can hold several quads for one bordered or rounded element (SKILL.md X8): search it,
  do not count it.
- A test that counts draws moves the mouse into the window before it starts to count, if it uses the
  mouse at all.
- Do not call `env_logger::init()` in a test: `#[gpui::test]` has installed a logger already, and a
  second one panics. Set `RUST_LOG` instead.
- Do not spawn real threads or sleep in a test; the `gpui-test` skill lists work that escapes GPUI's
  executors as a cause of non-determinism. Put the thing under test behind a trait or a channel and
  feed it from the test.
- Examples inside GPUI: `gpui:examples/testing.rs#test_counter_in_window` (window, actions, async,
  `allow_parking`, random operations), `gpui:examples/view_example/example_tests.rs#add_window_view`. The guide's
  `docs/src/concepts/testing.md` explains the contexts and the frame calls.
