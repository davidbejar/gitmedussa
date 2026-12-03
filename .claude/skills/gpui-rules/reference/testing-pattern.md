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
gpui = { git = "https://github.com/zed-industries/zed", rev = "7ac54b354902618be46dccf90c06edffdf0b87dd" }

[dev-dependencies]
gpui = { git = "https://github.com/zed-industries/zed", rev = "7ac54b354902618be46dccf90c06edffdf0b87dd", features = ["test-support"] }
# plus `rand` if a test takes a `StdRng` parameter
```

Proof: `probe:Cargo.toml#features = ["test-support"]`. Run plain `cargo test` (debug): `debug_bounds`
needs `debug_assertions` and `test-support` (`gpui:src/elements/div.rs#Selectors are only recorded in debug builds`).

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

```rust
#[gpui::test]
fn dragging_a_row_onto_another_opens_the_drop_menu(cx: &mut TestAppContext) {
    cx.update(|cx| { my_app::bind_keys(cx); });                       // key bindings
    let data = test_data();                                            // built in memory
    let (view, cx) = cx.add_window_view(|window, cx| MyView::new(data, window, cx));
    cx.run_until_parked();                                             // first frame, async work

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

(From `probe:tests/drag_drop.rs#dragging_a_row_onto_another_opens_the_drop_menu_and_escape_closes_it`.)
`add_window_view` shadows `cx` with a `VisualTestContext` that acts as window and app.

## Input recipes (each proven in the probe)

| Interaction | Calls | Proof |
|---|---|---|
| click | `simulate_click(point, Modifiers::none())` | `probe:tests/interactions.rs#simulate_click` |
| right click | `simulate_mouse_down(.., MouseButton::Right, ..)` then `simulate_mouse_up` | `probe:tests/interactions.rs#MouseButton::Right` |
| hover | `simulate_mouse_move(point, None, mods)` (second argument is the pressed button) | `probe:tests/interactions.rs#simulate_mouse_move(reset, None` |
| keys | `simulate_keystrokes("down down up")`, space-separated, GPUI names (`escape`, `pagedown`) | `probe:tests/interactions.rs#simulate_keystrokes("home pagedown")` |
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
- Time: advance the clock with `cx.executor().advance_clock(d)`, then `run_until_parked()`.
- Do not spawn real threads or sleep in a test; the `gpui-test` skill lists work that escapes GPUI's
  executors as a cause of non-determinism. Put the thing under test behind a trait or a channel and
  feed it from the test.
- Examples inside GPUI: `gpui:examples/testing.rs#test_counter_in_window` (window, actions, async,
  `allow_parking`, random operations), `gpui:examples/view_example/example_tests.rs#add_window_view`.
