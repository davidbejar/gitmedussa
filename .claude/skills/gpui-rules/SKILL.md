---
name: gpui-rules
description: Rules for writing GPUI code in gitMedussa, checked against the exact GPUI the product pins. Load before any work on GPUI views, elements, state and entities, async or background work, input, key bindings, mouse and drag and drop, lists, custom painting or GPUI tests in this repository.
---

# GPUI rules for gitMedussa

GPUI has almost no written documentation: its source is the documentation. These rules were each
checked against the source of the commit this product pins, and each one points at where it is
proven. If a rule and the source disagree, the source wins; fix the rule.

**Citation key** (every backticked `<prefix>:<path>#<symbol>` is a real place; `check-citations.py` in
this folder re-checks all of them):

- `gpui:` is `crates/gpui/` in the Zed checkout at the pin, `zed:` is the root of that checkout,
  `gpuiplat:`, `gpuimacros:`, `macos:`, `windows:`, `scheduler:` are `crates/gpui_platform/`,
  `gpui_macros/`, `gpui_macos/`, `gpui_windows/`, `scheduler/`; `repo:` is this repository's root.
- `probe:` is `spikes/probe-gpui/` in this repository. `spikes/` is frozen reference code: read it,
  prove a rule with it, but do not copy it into the product (rewrite test-first).
- `NOTES` is `spikes/probe-gpui/NOTES.md`.

Companion files: [testing pattern](reference/testing-pattern.md) (how we write UI tests),
[source map](reference/source-map.md) (what to read first in GPUI), [verification
log](reference/verification-log.md) (corrections to the probe's notes, dropped rules, how this was
checked). Tests of GPUI behaviour: also load the `gpui-test` skill and its `PINNED-VERSION-NOTES.md`.

## 1. Where the truth is

- **T1. The pin is Zed commit `0b8d056a5f11bb26f25ab3370523102612b20d84` (2026-12-05).** It moved
  from `7ac54b3` (2026-11-30, still the probe's pin) on 2026-12-10 to take the macOS fix that
  rebuilds a window's display link when it becomes visible again (Zed #67878). Depend on `gpui` and
  `gpui_platform` by git `rev`, never by version. Reason: the crates.io `gpui` (0.2.2) is stale and
  `gpui_platform` is not published (`probe:NOTES.md#Documentation gaps`). Proof: `repo:Cargo.toml#rev = "0b8d056a5f11bb26f25ab3370523102612b20d84"`,
  `macos:src/window.rs#fn rebuild_view_display_link`.
- **T2. Read the source locally, not from the web.** It is at
  `~/.cargo/git/checkouts/zed-*/0b8d056*/` (any cargo build of the pin puts it there). Web pages,
  blog posts and community skills describe other versions; use them only as a topic list. Proof:
  `probe:NOTES.md#There is no API reference beyond rustdoc comments`.
- **T3. Read in this order:** `gpui:src/_ownership_and_data_flow.rs`, `gpui:docs/contexts.md`,
  `gpui:docs/key_dispatch.md` (its code snippets are out of date, see K7), then the example nearest
  to your task (`reference/source-map.md`), then the rustdoc on the element or method itself. Proof:
  `probe:NOTES.md#The rustdoc`.
- **T4. The git dependency needs the workspace `[patch.crates-io]`.** A git dependency does not
  inherit Zed's patches; copy `async-task` and `calloop` entries from the probe. Proof:
  `probe:Cargo.toml#[patch.crates-io]`.
- **T5. `test-support` is a dev-dependency only.** Reason: it must not reach the release graph.
  Proof: `probe:Cargo.toml#features = ["test-support"]`, `probe:NOTES.md#Toolkit`.
- **T6. Do not use Zed's `ui`/`editor` crates, and do not add `gpui-component`.**
  Reason: Zed's crates need Zed's theme and settings globals (`probe:NOTES.md#What was used`).
  The maintainer decided on 2026-12-04 that UI parts are built by us on plain `gpui`
  (`repo:docs/decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md`); these rules cover
  plain `gpui` only. Reading Zed's `ui` crate to learn how a part works (L10, L11) is fine.

## 2. Start-up and windows

- **S1. Start with `gpui_platform::application().run(|cx: &mut App| ..)`.** The closure is the
  whole app: open windows, bind keys, register fonts inside it. Proof:
  `gpuiplat:src/gpui_platform.rs#pub fn application`, `probe:src/main.rs#.run(move |cx: &mut App|`.
- **S2. Register fonts and assets before opening the window.** `cx.text_system().add_fonts(..)` and
  `Application::with_assets(..)`, so they exist when the first frame is drawn. Proof:
  `gpui:src/text_system.rs#pub fn add_fonts`, `gpui:src/app.rs#pub fn with_assets`,
  `probe:src/fonts.rs#pub fn load_fonts`.
- **S3. `cx.open_window(..)` returns a `Task`; the window is opened, and drawn once, when that task
  runs.** It spawns a foreground task that builds the root view and draws once; the synchronous
  `open_window_sync` is `pub(crate)`. Called in the `run` closure, the open runs on the next turn of
  the main thread's queue, right after the closure returns. Dropping the task while it is pending
  cancels the open; the task fails when the platform cannot make a window or the app is quitting.
  The build closure must be `'static`. Keep the root view's constructor and first `render` cheap:
  they are on the start-up path (budget: first rows under 300 ms). Proof:
  `gpui:src/app.rs#Dropping a pending task cancels the request`, `gpui:src/app.rs#pub(crate) fn open_window_sync`,
  `gpui:src/app.rs#allow a window to draw at least once before returning`.
- **S4. Build the root view inside the `open_window` closure and focus it there**
  (`window.focus(&handle, cx)`), then `cx.activate(true)`. Reason: key bindings are dispatched from the
  focused element, so something must hold focus (K4). Proof: `probe:src/main.rs#window.focus(&view.focus_handle(cx), cx)`,
  `gpui:src/window.rs#pub fn focus(&mut self, handle: &FocusHandle`.
- **S5. Size with `Bounds::centered(None, size(px(w), px(h)), cx)`** inside `WindowOptions`. Proof:
  `gpui:src/geometry.rs#pub fn centered(display_id`.
- **S6. Release builds on Windows need `windows_subsystem = "windows"`** or a console window opens.
  Proof: `probe:src/main.rs#windows_subsystem`.
- **S7. Start background work before GPUI starts with a plain `std::thread`, and hand its result over
  through a channel.** `main` runs before `Application::run`, which blocks until the app ends, and the
  `run` closure is `'static + FnOnce` and need not be `Send`, so the receiving end can be moved into
  it. The API also offers `Application::background_executor()` and `foreground_executor()` before
  `run`; nobody here has run work on them that early, so do not rely on them. The probe did its
  blocking load in `main`, before `run`. Proof: `gpui:src/app.rs#pub fn run<F>(self, on_finish_launching: F)`,
  `gpui:src/app.rs#blocks for the lifetime of the app`, `gpui:src/app.rs#pub fn background_executor(&self) -> BackgroundExecutor`,
  `probe:src/main.rs#Snapshot::load(&args.snapshot)`.
- **S8. A view created later takes what the early work produced without waiting; the first frame
  cannot wait for a task.** The build closure and the first draw run inside the open's own task
  (S3), before any task they start can run: what the constructor takes from a channel
  with a non-blocking read is in the first draw, anything else costs at least one more draw (the
  probe's streamed first rows came after a first frame with zero rows). Shared state can be an entity
  made in the `run` closure before any window exists (`cx.new` is on `App`); one `cx.spawn` task
  drains the channel into it (A11) and the view `cx.observe`s it (E5). Never read a channel in
  `render` (R1). Each part is read in the source; the whole was not run. Proof:
  `gpui:src/app.rs#allow a window to draw at least once before returning`, `probe:NOTES.md#after a first frame with zero`,
  `gpui:src/gpui.rs#fn new<T: 'static>(&mut self, build_entity`, `gpui:src/app/context.rs#pub fn observe<W>(`.
- **S9. What needs the window handle right after the open runs in the open's own update: a
  `cx.defer` registered in the build closure.** The open task's `cx.update` is the outermost update,
  so its effects, this defer among them, run when it ends: after the first draw and after the window
  is stored, in the same turn of the main queue, before any task the build started. The handle is
  `window.window_handle().downcast::<V>()` (W6). Awaiting the open task (what Zed's own call sites
  do) runs the rest one more turn later, as a separate entry in the main queue, where a frame can
  come first. The defer runs before effects queued after it in that update (the window's appearance
  callback, effects of the first draw), not after all of them. Run by the product's tests on the
  test platform, never timed on a screen. Proof: `gpui:src/app.rs#cx.update(|cx| {`,
  `gpui:src/app.rs#pub(crate) fn finish_update`, `gpui:src/app.rs#cx.windows.get_mut(id).unwrap().replace(Box::new(window));`,
  `gpui:src/window.rs#pub fn downcast<T: 'static>(&self) -> Option<WindowHandle<T>>`, `repo:crates/gitmedussa/src/main_window.rs#pub(crate) fn when_opened`.

## 3. Entities, contexts, ownership

- **E1. State lives in the `App`; you hold handles.** `cx.new(|cx| State{..})` returns an
  `Entity<T>`; read with `.read(cx)` / `.read_with`, change with `.update(cx, |t, cx| ..)`. A view is
  an entity that implements `Render`. Proof: `gpui:src/_ownership_and_data_flow.rs#It's merely an inert identifier`.
- **E2. Never update an entity from inside its own update** (or read it while it is updated): GPUI
  panics. Reason: the entity is leased out. Defer the second step with `cx.defer(..)` /
  `window.defer(..)` or restructure. Proof: `gpui:src/app/entity_map.rs#double_lease_panic`.
- **E3. Inside a closure use the closure's `cx`, never the outer one** (two borrows of the app).
  Proof: `zed:AGENTS.md#provided to the closure must be used`.
- **E4. Call `cx.notify()` after every change that affects what is drawn, and only then.** Reason:
  an idle app draws nothing (E8, F2); a missing notify shows stale pixels, a spurious one costs a
  frame. Proof: `gpui:src/app/context.rs#pub fn notify`, `probe:src/app.rs#cx.notify()`.
- **E5. Observe or subscribe, and keep the `Subscription`.** `cx.subscribe_in(&other, window, |this,
  other, event, window, cx| ..)` returns a `Subscription` that cancels when dropped: store it in a
  field (`_subscriptions: Vec<Subscription>`) or call `.detach()`. Proof:
  `gpui:src/subscription.rs#When dropped, the subscription`, `probe:src/app.rs#_subscriptions`.
- **E6. Typed events: `impl EventEmitter<MyEvent> for T {}` plus `cx.emit(MyEvent)`.** Use for
  child-to-parent messages (the filter input tells the view its text changed). Proof:
  `probe:src/text_input.rs#impl EventEmitter<InputChanged> for TextInput`,
  `gpui:src/app/context.rs#pub fn emit`.
- **E7. Across `.await` and in long-lived closures hold a `WeakEntity`.** `cx.spawn` hands you
  `this: WeakEntity<T>`; `this.update(cx, ..)` returns `Result` and fails once the entity is gone.
  Strong handles stored in each other are never dropped (cycle). Proof:
  `gpui:src/app/context.rs#pub fn spawn<`, `gpui:src/app/entity_map.rs#Returns an error if the entity has`,
  `zed:AGENTS.md#mutually recursive handles`.
- **E8. Child views can be cached with `entity.cached(style)`:** the subtree is reused until that
  entity notifies. It needs a definite size. Not exercised by the probe; measure before relying on
  it. Proof: `gpui:src/view.rs#pub fn cached(self, style: StyleRefinement)`.

## 4. Rendering and elements

- **R1. `render` runs on every draw of the window for every view that is not cached: keep it to
  building elements.** No I/O, no parsing, no sorting 100,000 things. Compute in `update` or
  listeners, store the result, draw it. Reason: a draw re-renders the whole uncached tree and the
  budget is 8.3 ms at 120 Hz (the probe missed the 95%-on-time mark, `repo:docs/research/ui-toolkit-probe-results.md#Fail: 85.96 to 88.83%`).
  Proof: `gpui:src/view.rs#let mut element = render(window, cx);` (the uncached branch of `request_layout_view`).
- **R2. Give an element `.id(..)` before using `on_click`, `on_hover` (stateful handlers), drag or
  scroll tracking.** `id` turns a `Div` into `Stateful<Div>`. Proof:
  `gpui:src/elements/div.rs#pub trait StatefulInteractiveElement`.
- **R3. Handlers that need view state use `cx.listener(|this, event, window, cx| ..)`.** Write the
  `cx.listener(..)` call inline at the `.on_*` site: wrapping it in a helper closure fails with
  lifetime errors on edition 2021. Proof: `gpui:src/app/context.rs#pub fn listener<E`,
  `probe:NOTES.md#Build-and-fix rounds`, round 4.
- **R4. Conditional styling with `.when(cond, |d| d.bg(..))` and `.map(|d| ..)`** from
  `FluentBuilder` (in `gpui::prelude`). Proof: `gpui:src/util.rs#fn when(self, condition: bool`.
- **R5. Text is `SharedString`.** Clone is cheap. For text that lives as long as the program use
  `SharedString::new_static` (a `&'static str` is not copied). Copy only per-row strings that must
  be built (dates). Proof: `gpui:../gpui_shared_string/gpui_shared_string.rs#pub const fn new_static`,
  `probe:NOTES.md#What was used`, row "Text".
- **R6. Ellipsis: `.truncate()` (overflow hidden + no wrap + ellipsis) on the text element, and
  `.min_w_0()` on a flex child so it may shrink below its content.** Proof:
  `gpui:src/styled.rs#overflow_hidden().whitespace_nowrap().text_ellipsis()`, `probe:src/app.rs#.min_w_0().truncate()`.
- **R7. Layout is flexbox via Taffy with Tailwind-style names, but the names are not uniform:**
  `flex_1()` takes nothing, `flex_shrink(f32)` takes a number, `flex_none()`, `size_full()`,
  `h(px(..))`. When unsure, grep `gpui:src/styled.rs`. Proof: `gpui:src/styled.rs#fn flex_shrink(mut self, shrink: f32)`.
- **R8. Lengths are `Pixels`:** `px(12.)`; convert with `f32::from(pixels)`. Proof:
  `probe:src/app.rs#f32::from(ev.event.position.x`.

## 5. Very long lists (100,000 rows)

- **L1. Use `uniform_list(id, count, processor)` for every long list.** It builds only the visible
  range, so 100,000 rows cost the same as 40. Never make 100,000 elements. Proof:
  `gpui:src/elements/uniform_list.rs#pub fn uniform_list<R>`, `probe:src/app.rs#uniform_list(`.
- **L2. All rows must have the same height.** The list measures item 0 and lays out the rest by
  arithmetic; that is why it is fast. Variable heights need `list(ListState, ..)` instead
  (slower; not used by the probe). Proof: `gpui:src/elements/uniform_list.rs#simply measures`,
  `gpui:src/elements/list.rs#pub fn list(`.
- **L3. The row closure is `'static` and gets `Range<usize>`: use `cx.processor(|this, range, window,
  cx| ..)`** to reach the view, and return a `Vec` of the elements for that range only. Proof:
  `gpui:src/app/context.rs#pub fn processor<E, R>`, `probe:src/app.rs#cx.processor(|this, range: Range<usize>`.
- **L4. Keep the data outside the elements.** Store rows in a compact structure and fill a small
  reusable buffer for the visible range per frame (the probe's `Rows::fill`), never one `String` per
  row up front. Proof: `probe:src/app.rs#.fill(range.start as u32..range.end as u32`.
- **L5. Give the list a fixed or maximum height:** the list renders only the visible subset when it
  sits in a container with such a height (the probe: `.flex_1()` list in a flex column whose parent
  has `.min_h_0()`). Proof: `gpui:src/elements/uniform_list.rs#fixed (or max) height`.
- **L6. Keep a `UniformListScrollHandle` in the view and pass it with `.track_scroll(&handle)` every
  frame.** Scroll to a row with `handle.scroll_to_item(ix, ScrollStrategy::Nearest)`; set a pixel
  offset on `handle.0.borrow().base_handle` with `set_offset(point(px(0.), px(-y)))` (offsets are
  negative). Proof: `gpui:src/elements/uniform_list.rs#pub fn scroll_to_item(&self, ix: usize`,
  `gpui:src/elements/div.rs#pub fn set_offset(&self, position`, `probe:src/app.rs#.track_scroll(&self.graph_scroll)`.
- **L7. There is no scrollbar element in `gpui`.** Draw your own if needed (L9 to L12). Proof:
  `probe:NOTES.md#What a real application would have to build itself`.
- **L8. The row closure runs more than once per frame, and not only for the visible range.**
  `uniform_list` calls it for one item (index 0, or `with_width_from_item`) to measure, in
  `request_layout` and again in `prepaint`, then for the visible range. It must accept any
  one-item range and stay cheap, and a buffer it fills (L4) is refilled by every call, so the last
  call is the one that counts. The measured item gives the height of every row and, with L13, the
  content width. Proof: `gpui:src/elements/uniform_list.rs#let item_size = self.measure_item(None, window, cx);`,
  `gpui:src/elements/uniform_list.rs#let longest_item_size = self.measure_item(None, window, cx);`,
  `gpui:src/elements/uniform_list.rs#(self.render_items)(item_ix..item_ix + 1`.
- **L9. Scroll state is read from the handle, and until the list has prepainted it is last
  frame's.** On `handle.0.borrow().base_handle`: `offset()` (zero or negative), `max_offset()` (content
  minus viewport, never negative) and `bounds()` (the viewport). The list writes them in `prepaint`
  and clamps the offset to `-max_offset..0` on both axes every frame; before the first prepaint
  `max_offset` and `bounds` are zero. In `render` you read last frame's `max_offset` and `bounds`, and an
  `offset()` that may be out of range: the wheel handler adds its delta unclamped and notifies, and the
  clamp only comes in the next prepaint. So clamp what you read to `-max_offset()..0` yourself, as Zed's
  scrollbar does in `thumb_ranges`. A canvas that comes after the list in the same parent should see
  this frame's values in its own prepaint (tree order; Zed's scrollbar reads them there; read, never
  run). `set_offset` stores its value unclamped and does not notify: call `cx.notify()` after it (the
  wheel handler notifies by itself). Proof: `zed:crates/ui/src/components/scrollbar.rs#.clamp(-max_offset, Pixels::ZERO)`,
  `gpui:src/elements/div.rs#scroll_offset.y += delta_y;`,
  `gpui:src/elements/div.rs#scroll_handle_state.max_offset = scroll_max;`,
  `gpui:src/elements/div.rs#scroll_offset.y = scroll_offset.y.clamp(-scroll_max.y, px(0.));`,
  `gpui:src/elements/div.rs#cx.notify(current_view);`, `zed:crates/ui/src/components/scrollbar.rs#offset: scroll_handle.offset(),`.
- **L10. A hand-built scrollbar is one `canvas` after the list; thumb and drag come from L9's
  numbers.** Thumb length is `track * viewport / (viewport + max_offset.y)` with a minimum; thumb top is
  `(track - thumb) * -offset.y / max_offset.y`. While dragging, each move sets `offset.y` to
  `-max_offset.y * (pointer - track top - grab) / (track - thumb)`, with the pointer term clamped to the
  track, then notifies; `grab` is where inside the thumb the press landed. At 100,000 rows the thumb
  sits at its minimum length, so map to pixels, not to row numbers. Draw no thumb when `max_offset.y`
  is zero or the thumb would not fit the track, or the formulas divide by zero (Zed returns no thumb
  then). Zed's `ui` crate has this
  (`compute_click_offset`): read it, do not depend on it (T6). The formulas are our reading of that
  function, not run. Proof: `zed:crates/ui/src/components/scrollbar.rs#fn compute_click_offset`,
  `gpui:src/elements/uniform_list.rs#pub struct UniformListScrollHandle`.
- **L11. A drag keeps its listener for the whole drag, listens in the capture phase, and ends on any
  mouse up.** Listeners registered in paint last one frame and see every mouse event of their type in
  both phases (P11). Zed's scrollbar switches to `DispatchPhase::Capture` while dragging and calls
  `cx.stop_propagation()` so the rows underneath do not react. Move events keep coming when the pointer
  leaves the window with the button held: on Windows the backend calls `SetCapture` on button down
  and `ReleaseCapture` on button up; macOS handles `mouseDragged:` (that the OS keeps delivering
  them was not read). `window.capture_pointer(hitbox.id)` exists, but all it does is make
  `is_hovered` true for that hitbox until the next mouse up, when it releases itself; it routes
  nothing, and every other listener still gets the events. Nothing in the checkout calls it: read,
  never run. Proof: `gpui:src/window.rs#if window.captured_hitbox == Some(self) {`,
  `zed:crates/ui/src/components/scrollbar.rs#capture_phase = DispatchPhase::Capture;`,
  `windows:src/events.rs#unsafe { SetCapture(handle) };`, `macos:src/window.rs#sel!(mouseDragged:)`,
  `gpui:src/window.rs#pub fn capture_pointer`.
- **L12. `uniform_list` has no autoscroll while dragging; build it from frames.** `request_autoscroll`
  is consumed only by `List`, and moves stop arriving when the pointer rests outside the list, so a move
  handler alone cannot keep scrolling. Our plan, not run: each move during the drag stores a speed
  from how far the pointer is above or below the viewport; while the speed is not zero `render`
  adds `speed * elapsed` (not a fixed step) to the offset (L9) and calls
  `window.request_animation_frame()` (A7); mouse up sets the speed to zero, so idle stays idle. Take
  the time from `cx.background_executor().now()`, not `Instant::now()`, so a test can advance the fake
  clock (X6). Proof: `gpui:src/executor.rs#allows the use`,
  `gpui:src/window.rs#pub fn request_autoscroll`, `gpui:src/elements/list.rs#window.take_autoscroll();`,
  `gpui:src/window.rs#pub fn request_animation_frame`.
- **L13. Horizontal scroll next to a `uniform_list` uses `Unconstrained`, and the content width is
  the width of one measured item.** `.with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)`
  turns x scrolling on. The content is as wide as the item picked by `with_width_from_item` (default 0;
  L8), and a row is offered only the list width plus the current x offset, so give rows an explicit
  width (`.w(px(content))`) rather than relying on stretching. The x offset is clamped to
  `-max_offset.x..0` and reset to 0 when the content fits. Anything outside the list, such as a column
  header, must be shifted by `offset().x` in `render`, clamped to `-max_offset().x..0` first (L9):
  the raw value can overshoot the end stops after a wheel event, and the rows are clamped in prepaint.
  Read, never run: neither the probe nor any test found exercises this. Proof: `gpui:src/elements/uniform_list.rs#pub fn with_horizontal_sizing_behavior`,
  `gpui:src/elements/uniform_list.rs#padded_bounds.size.width.max(longest_item_size.width)`,
  `gpui:src/elements/uniform_list.rs#padded_bounds.size.width + scroll_offset.x.abs()`,
  `gpui:src/elements/uniform_list.rs#shared_scroll_offset.borrow_mut().x = Pixels::ZERO;`.

## 6. Custom painting (the commit graph is painted, not built from elements)

- **P1. Paint with `canvas(prepaint, paint)`** placed `.absolute().size_full()` inside a
  `.relative()` cell of known size. `paint` receives the cell `Bounds` and the `Window`. Proof:
  `gpui:src/elements/canvas.rs#pub fn canvas<T>`, `probe:src/graph.rs#canvas(`.
- **P2. Straight lines and rectangles are `window.paint_quad(fill(bounds, color))`**, not paths.
  Reason: quads are the cheapest primitive. Proof: `gpui:src/window.rs#pub fn paint_quad`,
  `probe:src/graph.rs#let vline`.
- **P3. Curves are `PathBuilder::stroke(width)` with `move_to` / `curve_to(to, ctrl)`; `build()` is
  fallible; draw with `window.paint_path(path, color)`.** Note the argument order: end point first,
  control point second. Batch all curves of one colour into one path per row. Proof:
  `gpui:src/path_builder.rs#pub fn curve_to(&mut self, to`, `gpui:src/window.rs#pub fn paint_path`,
  `probe:src/graph.rs#PathBuilder::stroke`.
- **P4. Clip to the cell with `window.with_content_mask(Some(ContentMask{ bounds }), |window| ..)`
  and skip geometry that lies outside it** (the probe culls lanes right of the 360 px column).
  Proof: `gpui:src/window.rs#pub fn with_content_mask`, `probe:src/graph.rs#with_content_mask`.
- **P5. Painting methods work only during the paint phase** (inside a `canvas` paint closure or an
  `Element::paint`), not in `render`. Proof: `gpui:src/window.rs#should only be called as part of the paint phase`.
- **P6. Write a custom `Element` only when a canvas is not enough** (text with a cursor, IME): the
  trait has `request_layout`, `prepaint`, `paint` and associated state types. Proof:
  `gpui:src/element.rs#pub trait Element`, `probe:src/text_input.rs#impl Element for TextElement`.
- **P7. Shape single lines with `window.text_system().shape_line(text, font_size, &runs, None)`;
  the text must not contain a newline** (debug assertion). Proof: `gpui:src/text_system.rs#pub fn shape_line`.
- **P8. Per-row canvases were not the measured cost at 100,000 rows** (switching lane painting off
  did not change frame times; preliminary and noisy runs, not repeated with the final harness); do
  not optimise the painting before profiling the row layout. Proof:
  `probe:NOTES.md#The lanes are not the cost`.
- **P9. Layout and quads are snapped to whole device pixels; paths are not.** Layout rounds authored
  lengths and then every element's edges in device space (ties toward zero), and a list row's
  fractional offset is snapped too, so the `Bounds` a `canvas` gets start and end on whole device
  pixels. `paint_quad` then rounds each of its four edges again, one by one: the device width is
  `round(right) - round(left)`, a fill thinner than one device pixel can round to nothing, and only
  border and underline widths have a one-pixel minimum. `paint_path` has no snapping step, so
  curves are anti-aliased wherever they fall. Traced by reading, never seen on a screen; a test can
  read the snapped quads back (X8). Proof:
  `gpui:src/taffy.rs#Post-layout edge snapping`, `gpui:src/taffy.rs#absolute_outer_origin.map(round_half_toward_zero)`,
  `gpui:src/window.rs#let snapped_offset = self.pixel_snap_point(self.element_offset());`,
  `gpui:src/window.rs#fn snap_bounds`, `gpui:src/util.rs#pub(crate) fn round_stroke_to_device_pixel`,
  `gpui:src/scene.rs#let mut tiles = path.bin(scale_factor);`.
- **P10. For crisp one- and two-pixel lines, do the geometry in whole device pixels.** With
  `s = window.scale_factor()`, write every lane x, line width and row edge as `px(n as f32 / s)` for a whole
  `n`. Such an edge rounds back to exactly `n`, so a line of `m` device pixels is `m` wide wherever it
  stands (the formulas, computed by hand in f32 for scales 1, 1.25, 1.5, 1.75, 2, 2.25 and 3 over 5,000
  positions, and no case failed). Logical widths do not hold: a 1 px fill came out 1 or 2 device
  pixels wide at 1.25, 1.5 and 1.75, and a 2 px fill 2 or 3 at 1.25, always 3 at 1.5, 3 or 4 at 1.75;
  only whole-number scales (1, 2, 3) give a constant width, and 2.25 varies too. So lanes of one graph can differ at Windows scales. Authored
  lengths are rounded to device pixels before layout, so read back the row height the list measured
  (L8). Rows meet without gaps when the row height is a whole number of device pixels, because every row
  edge is then moved by the same rounding; at a scroll fraction of exactly half a device pixel f32
  noise could still split two shared edges by one pixel (not excluded). Cheap guard: paint each row's
  fill and lane lines one device pixel (`1/s`) longer at the bottom; the next row paints over it. At
  scale 2 the probe's 2 px lane quads were sharp in a screenshot; no fractional scale was ever looked
  at. The widths can be tested: draw at 1.25 and 1.5 (X8) and check `window.painted_quads()`. Proof: `gpui:src/util.rs#pub(crate) fn round_to_device_pixel`, `gpui:src/window.rs#pub fn scale_factor(&self) -> f32`,
  `gpui:src/taffy.rs#round_to_device_pixel(size.width.0, scale_factor)`,
  `probe:NOTES.md#the 2 px vertical lanes drawn as quads`.
- **P11. Hit-test a painted cell with one hitbox for the cell, then work out the rest inside it.**
  In the `canvas` prepaint closure call `window.insert_hitbox(bounds, HitboxBehavior::Normal)` and return
  it; paint gets it back. Mouse listeners are registered in paint with `window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| ..)`,
  are dropped after one frame, and are called for every event of that type in both phases, so test
  `phase == DispatchPhase::Bubble && hitbox.is_hovered(window)` first, as `div` does. Find which lane, node or
  chip was hit with a pure function of `ev.position - bounds.origin` and the layout data the painting
  used (X7): a hit test walks every hitbox of the frame, so do not insert one per lane or chip. The
  hitbox is clipped by the content mask in force (the list's). If a whole row reacts, put `on_click` or
  `on_mouse_down` on the row `div` (R2) and use the canvas only for the position. Read, never run: the
  probe has no hitbox of its own. Proof:
  `gpui:src/window.rs#pub fn insert_hitbox`, `gpui:src/window.rs#pub fn on_mouse_event<Event: MouseEvent>`,
  `gpui:src/elements/div.rs#&& hitbox.is_hovered(window)`, `gpui:src/window.rs#for hitbox in self.hitboxes.iter().rev()`,
  `gpui:src/window.rs#let bounds = hitbox.bounds.intersect(&hitbox.content_mask.bounds);`.
- **P12. Hover and cursor of a painted cell are yours to wire.** `hitbox.is_hovered(window)` in paint is
  this frame's answer (the hit test is redone after every prepaint, so rows moving under a still pointer
  update), but it is false while the last input was the keyboard and when an `.occlude()` hitbox is in
  front. Nothing redraws when hover changes: keep the hovered cell in the view, set it from a
  `MouseMoveEvent` listener through a `WeakEntity` (E7), and `cx.notify(view_id)` only when it
  changed (E4); `div` does the same with `window.current_view()`, which you take in paint. Cursor:
  `window.set_cursor_style(CursorStyle::PointingHand, &hitbox)` in paint; the last request whose hitbox is
  hovered wins. Read, never run. Proof: `gpui:src/window.rs#self.mouse_hit_test = self.next_frame.hit_test(self.mouse_position);`,
  `gpui:src/window.rs#if window.last_input_was_keyboard() {`, `gpui:src/elements/div.rs#hover_state.borrow_mut().element = hovered;`,
  `gpui:src/window.rs#pub fn set_cursor_style(&mut self, style: CursorStyle, hitbox: &Hitbox)`,
  `gpui:src/window.rs#pub fn current_view(&self) -> EntityId`, `gpui:src/platform.rs#PointingHand`.

## 7. Styling, fonts, icons

- **Y1. Keep colours as tokens in one module** (`0xRRGGBB` constants and `c(hex)`, `ca(hex, alpha)`
  helpers) taken from the approved mockup, not literals scattered in views. Proof:
  `probe:src/theme.rs#pub fn ca`, `gpui:src/color.rs#pub fn rgb`.
- **Y2. Embed fonts with `include_bytes!` and name them with `.font_family("Inter")`.** Fonts cost
  binary size (6 files = 2.2 MB of 15 MB in the probe). On macOS the `font-kit` feature of
  `gpui_platform` is required or no glyphs are drawn. Proof: `probe:src/fonts.rs#include_bytes!`,
  `gpui:README.md#renders no glyphs`.
- **Y3. Icons are SVGs served by an `AssetSource` and drawn with `svg().path("icons/x.svg")`;
  draw them with `stroke="black"` and colour them with `.text_color(..)`.** Proof:
  `gpui:src/elements/svg.rs#pub fn path`, `probe:src/fonts.rs#impl AssetSource for Icons`.
- **Y4. State styles: `.hover(|s| s.bg(..))`, `.cursor_pointer()`, `.cursor_col_resize()`,
  `.shadow_lg()`, `.rounded(px(..))`, `.text_size(px(..))`, `.line_height(px(..))`.** Proof:
  `gpui:src/elements/div.rs#fn hover(`, `gpuimacros:src/styles.rs#fn cursor_col_resize`.

## 8. Actions, key bindings, focus

- **K1. Declare actions with `actions!(namespace, [A, B])` and bind with
  `cx.bind_keys([KeyBinding::new("down", SelectNext, Some("Graph"))])`.** The third argument is the
  key context. Bind once at start-up, and in tests. Proof: `gpui:src/action.rs#macro_rules! actions`, `probe:src/app.rs#pub fn bind_keys`.
- **K2. `KeyBinding::new` takes a `&'static str`:** a literal, not `&format!(..)`. Reason: it panics on
  a bad string at run time (`InvalidKeystrokeError`), so every binding needs a test run. Proof:
  `gpui:src/keymap/binding.rs#pub fn new<A: Action>(keystrokes: &'static str`.
- **K3. Modifiers in key strings are `ctrl alt shift cmd fn` (`super`, `win` are aliases of `cmd`).
  `secondary-` is NOT accepted by `KeyBinding::new`.** Use `cfg(target_os = "macos")` to pick `cmd-`
  or `ctrl-` (the probe), or build the binding with `KeyBinding::load(.., cx)`, which resolves
  `secondary-` (read in the source, not run by us). Key names are lower case: `escape`, `pageup`,
  `pagedown`, `home`, `end`, `backspace`. Proof: `gpui:src/platform/keystroke.rs#eq_ignore_ascii_case("secondary")`,
  `probe:src/text_input.rs#cfg(target_os = "macos")`.
- **K4. Keyboard handling is: `key_context("Graph")` + `.track_focus(&focus_handle)` +
  `.on_action(cx.listener(Self::method))` on one element, and a binding for that context.** The
  binding fires only when focus is inside an element carrying that context (with nothing focused,
  dispatch starts at the root, so only the root's context applies). Proof:
  `probe:src/app.rs#.key_context("Graph")`, `gpui:docs/key_dispatch.md#declare a _key context_`.
- **K5. A view that takes keys implements `Focusable` and owns a `FocusHandle` from
  `cx.focus_handle()`.** A mouse press inside a tracked element focuses it, unless a handler that
  runs first (for example on a child) calls `window.prevent_default()` (it is on `Window`; the
  source comment's `cx.prevent_default()` is stale). Proof: `probe:src/app.rs#impl Focusable for ProbeView`,
  `gpui:src/elements/div.rs#automatically transfer focus when hitting the element`,
  `gpui:src/window.rs#pub fn prevent_default(&mut self)`.
- **K6. Action handlers are methods `fn select_next(&mut self, _: &SelectNext, window: &mut Window,
  cx: &mut Context<Self>)`** registered through `cx.listener`. Proof: `probe:src/app.rs#fn select_next`.
- **K7. `docs/key_dispatch.md` shows `on_action(|this: &mut Menu, ..|)`; that is out of date.** The
  real handler is `Fn(&A, &mut Window, &mut App)`, so go through `cx.listener`. Proof:
  `gpui:src/elements/div.rs#pub fn on_action<A: Action>(&mut self, listener: impl Fn(&A, &mut Window, &mut App)`.

## 9. Mouse, drag and drop, menus

- **M1. Right-click is `.on_mouse_down(MouseButton::Right, cx.listener(..))`**; open the menu at
  `ev.position`. Proof: `probe:src/app.rs#MouseButton::Right`, `gpui:src/elements/div.rs#pub fn on_mouse_down(`.
- **M2. A popup menu is `deferred(anchored().position(p).snap_to_window_with_margin(px(8.)).child(panel))
  .with_priority(n)`.** `deferred` paints it after (above) the rest; `anchored` keeps it on screen.
  Give the panel `.occlude()` so clicks do not fall through to rows. Proof:
  `gpui:src/elements/deferred.rs#pub fn with_priority`, `gpui:src/elements/anchored.rs#pub fn snap_to_window_with_margin`,
  `probe:src/app.rs#fn menu_panel`.
- **M3. Close a menu on a press outside it, Escape, or a choice.** Two ways work. The probe used a
  full-window transparent backdrop (`deferred(div().absolute().size_full().occlude().on_mouse_down(..))`,
  lower priority than the menu). The product's menu uses `on_mouse_down_out` on its panel, which
  hears the press in the capture phase, so it can stop the press or pass it on (a right press
  outside is passed on, to open the menu where it landed). `on_mouse_down_out` alone counts a
  press on a submenu as outside, because the submenu lies outside the panel's bounds: the product
  records the submenu's bounds each frame (a `canvas` inside it) and ignores a press inside them.
  Proof: `probe:src/app.rs#fn render_backdrop`, `probe:NOTES.md#APIs that did not behave as I assumed`,
  `gpui:src/elements/div.rs#pub fn on_mouse_down_out(`,
  `repo:crates/gitmedussa/src/overlay/menu_view.rs#The submenu is`. Tested:
  `repo:crates/gitmedussa/tests/context_submenu.rs#a_click_on_a_submenu_item_chooses_it_and_nothing_else_happens`.
- **M4. Drag and drop is typed:** `.on_drag(payload, |payload, offset, window, cx| cx.new(|_| Ghost{..}))`
  on the source (the closure returns the view drawn under the pointer; `gpui::EmptyView` for none),
  `.drag_over::<Payload>(|style, payload, window, cx| style..)` for the hover look, and
  `.on_drop(cx.listener(|this, payload: &Payload, window, cx| ..))` on the target. One `on_drag` per
  element. A drag starts after the pointer moves more than 2 px. Proof:
  `gpui:src/elements/div.rs#pub fn on_drag<T, W>`, `gpui:src/elements/div.rs#const DRAG_THRESHOLD`,
  `probe:src/app.rs#.drag_over::<RowDrag>`.
- **M5. Dragging a divider is `on_drag(DividerDrag, ..)` on the handle plus `on_drag_move::<DividerDrag>`
  on the parent**, reading `ev.event.position` and `ev.bounds`. Proof: `probe:src/app.rs#on_drag_move(`.
- **M6. Escape during a drag: `cx.stop_active_drag(window)`.** Proof: `gpui:src/app.rs#pub fn stop_active_drag`.
- **M7. Files dropped from the OS arrive as the payload type `ExternalPaths`** on the same
  `on_drop::<ExternalPaths>` / `drag_over::<ExternalPaths>` API. Proof: `gpui:src/interactive.rs#pub struct ExternalPaths`.
- **M8. Wheel scrolling is `on_scroll(|&ScrollEvent, window, cx|)`; `on_scroll_wheel` is deprecated.**
  Proof: `gpui:src/elements/div.rs#renamed to`.
- **M9. Tooltips are built in: `.tooltip(|window, cx| cx.new(|_| Tip{..}).into())` on an element
  with `.id(..)`** (you supply the view; `hoverable_tooltip` keeps it open while the pointer is on
  it). It shows after 500 ms by default (`tooltip_show_delay(d)` changes it), so a test must
  advance the clock (X6). Not used by the probe. Proof: `gpui:src/elements/div.rs#fn tooltip(mut self, build_tooltip`,
  `gpui:src/elements/div.rs#const DEFAULT_TOOLTIP_SHOW_DELAY: Duration = Duration::from_millis(500)`.
- **M10. Resizable columns and panels: widths live in the view, one drag payload per handle.**
  Extends M5. Keep each width in a field. The handle is a thin `.id(..)` element with
  `.cursor_col_resize()` and `.on_drag(Handle::Graph, |_, _, _, cx| cx.new(|_| gpui::EmptyView))`; the
  parent has `.on_drag_move(cx.listener(|this, ev: &DragMoveEvent<Handle>, ..| ..))`, called for every
  mouse move of that drag type, inside the parent or not. Compute the new width from the pointer
  (`ev.event.position.x - ev.bounds.left()`, as the probe does), not from summed deltas, clamp it to a
  minimum, a maximum and what the neighbours need, then `cx.notify()`; `ev.drag(cx)` tells which handle
  when the payload is an enum. The dragged panel is `flex_none()` with a fixed width, the one that gives
  way is `flex_1().min_w_0()` (R6). A column header sitting above a horizontally scrolled list follows
  L13. The probe has a headless test that drags a divider; saving widths between launches and
  double-click to reset were not tried. Proof: `gpui:src/elements/div.rs#Useful for implementing draggable`,
  `gpui:src/elements/div.rs#pub fn drag<'b>(&self, cx: &'b App) -> &'b T`,
  `probe:src/app.rs#on_drag_move(`, `probe:tests/interactions.rs#fn dragging_the_divider_resizes_the_graph_column`.

- **M11. An overlay layer (the finder, later the menus) is a sibling of the window's shell, drawn
  `deferred`, with an `occlude`d full-window element; the keyboard goes in on open and back on close.**
  Five facts decide the shape, each read in the source:
  1. `occlude()` sets `HitboxBehavior::BlockMouse`: every hitbox behind it is ignored for hover,
     press and the wheel (`should_handle_scroll` is false too), so nothing behind can be clicked or
     scrolled. `block_mouse_except_scroll` is the variant that lets the wheel through. A press on
     the layer element itself, outside its `occlude`d child, is the click on the scrim.
  2. `deferred(..).with_priority(n)` paints after the whole tree and keeps the node it was declared
     in as the parent of its dispatch path (`defer_draw`), so an action started inside the layer
     still climbs through every ancestor of the declaration point.
  3. Because of 2, put the layer **beside** the element that carries the window's `on_action`
     handlers, not inside it, or Cmd+O and Cmd+R reach the window's handlers from the layer's text
     box. (`occlude` blocks the mouse only, never the keys.) The window's root is then a plain
     `div().size_full().relative()` with the shell and the layer as children; actions the layer
     should still pass on (the key that opens it, to toggle) are handled on that root.
  4. A binding in a deeper key context wins over a shallower one, so the text input's Escape
     (`ClearOrLeave`, clears first) beats the layer's `Dismiss` (Escape in context `Overlay`). To
     close at once instead, catch the input's action in the capture phase on an ancestor with
     `capture_action` and call `cx.stop_propagation()`: the capture handlers run first, and a stop
     there keeps the action from the bubble phase where the input's own handler is. Bubble-phase
     `on_action` handlers stop propagation by themselves; capture-phase ones do not.
  5. The keyboard: remember `window.focused(cx)` as a `WeakFocusHandle` before opening, give it
     back on close (the fallback if the handle's owner is gone), and call `window.focus` on the
     content's handle again at every frame it is not inside (`contains_focused`): the window's
     own `refocus` and `window.focus` calls from loads and errors run behind the layer.
  6. With nothing focused (the focused handle was dropped with its page), a key is looked up from the
     root node of the dispatch tree, which is the root view's own element: no `div`'s `on_action`
     is on that path, so no window key works. `MainView::render` gives the keyboard back to its
     own handle when nothing has it. Proof: `gpui:src/window.rs#fn focus_node_id_in_rendered_frame`.
  `on_mouse_down_out` is not needed here (the layer's own press is the click outside). Our code:
  `repo:crates/gitmedussa/src/overlay/mod.rs#pub struct Layer`, `repo:crates/gitmedussa/src/overlay/mod.rs#pub fn keep_focus`,
  `repo:crates/gitmedussa/src/main_window/finder_slot.rs#fn finder_layer`. Proof:
  `gpui:src/window.rs#hitbox.should_handle_scroll() == false`, `gpui:src/window.rs#if hitbox.behavior == HitboxBehavior::BlockMouse {`,
  `gpui:src/window.rs#let parent_node = self.next_frame.dispatch_tree.active_node_id().unwrap();`,
  `gpui:src/window.rs#// Capture phase for window actions.`, `gpui:src/window.rs#Actions stop propagation by default during the bubble phase`,
  `gpui:src/elements/div.rs#during the capture phase.`, `gpui:src/keymap.rs#Precedence is defined by the depth in the tree`,
  `gpui:src/app.rs#pub fn stop_propagation`, `gpui:src/window.rs#pub fn focused(&self, cx: &App) -> Option<FocusHandle>`.
  Tested: `repo:crates/gitmedussa/tests/overlay_layer.rs#with_a_layer_nothing_behind_can_be_clicked_or_scrolled`,
  `repo:crates/gitmedussa/tests/finder_window.rs#the_keys_of_the_window_do_nothing_while_the_finder_is_open`.
- **M12. A list of lines of different heights, with a known height each, is built by hand from a scroll
  container and two spacers; `uniform_list` cannot do it (L2).** Keep the line tops in a vector
  (the finder's `Model`), take the scroll offset from the `ScrollHandle` (clamped, L9), build only the
  lines that meet the view plus an overscan between a spacer as high as what is above and one as high
  as what is below, and scroll to a line with `handle.set_offset(point(px(0.), px(-offset)))`.
  The state is then pure arithmetic and a plain `#[test]`. The wheel works as in any
  `overflow_y_scroll` box (`track_scroll`). Proof: `gpui:src/elements/div.rs#pub fn set_offset(&self, position`,
  `repo:crates/gitmedussa/src/finder/model.rs#pub fn visible_lines`,
  `repo:crates/gitmedussa/tests/finder_view.rs#thousands_of_entries_draw_only_the_rows_in_view`.

## 10. Async work, threads, timers, frames

- **A1. All entity and UI work runs on one foreground thread. Anything that can take more than a
  millisecond (git, file I/O, parsing, sorting) runs elsewhere.** A listener or `render` that blocks
  stops painting and input. Proof: `zed:AGENTS.md#All use of entities and UI rendering occurs on a single foreground thread`,
  `gpui:src/app.rs#Spawns the future returned by the given function on the main thread`.
- **A2. Foreground async: `cx.spawn(async move |this, cx| { .. })`** (in a view; `this` is a
  `WeakEntity`, `cx` is `&mut AsyncApp`). Await things, then `this.update(cx, |v, cx| { ..; cx.notify() })`
  and stop the loop on `Err`. Proof: `gpui:src/app/context.rs#pub fn spawn<AsyncFn`,
  `probe:src/app.rs#cx.spawn(async move |this, cx|`.
- **A3. Background work: start a thread (or `cx.background_spawn(async move {..})`) and send results
  back through a channel that a foreground task drains.** The probe streams 100,000 rows as batches
  over `futures::channel::mpsc`; it sends counts, not row data, and the view reads rows lazily.
  `background_spawn` exists but the probe did not use it. Details and limits: A10 to A12. Proof: `probe:src/app.rs#futures::channel::mpsc::unbounded`,
  `gpui:src/app.rs#fn background_spawn<R>`.
- **A4. A `Task` that is dropped is cancelled.** Keep it in a field or call `.detach()`;
  `Task<Result<..>>` has `detach_and_log_err(cx)`. Proof: `scheduler:src/executor.rs#If you drop a task it will be cancelled`,
  `gpui:src/executor.rs#fn detach_and_log_err(self`.
- **A5. Timers are `cx.background_executor().timer(duration).await`** (never `std::thread::sleep` on
  the foreground; Zed's rule for tests is to avoid `smol::Timer`, which the test scheduler may not
  track). Proof: `gpui:src/executor.rs#pub fn timer(&self, duration`,
  `probe:src/app.rs#.timer(wait)`.
- **A6. `cx.defer(|cx| ..)` runs a closure at the end of the current effect cycle**, when the
  outermost update ends. Use it to run something after the current update finished (E2). A defer
  registered while a frame is drawn (in `render` or paint) runs after `Window::present()` returned,
  because the platform's frame callback wraps `draw()` and `present()` in one update. Exception: the
  first draw inside the open (S3) has no `present()`, so a defer from that draw runs before anything
  was presented; benchmark hooks must be armed after that draw (S9: a defer from the build closure,
  or after the open task). Proof:
  `gpui:src/app.rs#pub fn defer(&mut self`, `gpui:src/window.rs#drawing and presenting frame for window`,
  `gpui:src/app.rs#allow a window to draw at least once before returning`.
- **A7. Frame callbacks: `window.on_next_frame(cb)` runs once after the current frame;
  `window.request_animation_frame()` asks for one more frame.** Call the latter only while something
  really animates, and check `cx.reduce_motion()` for decorative motion. Reason: idle must draw
  nothing. Proof: `gpui:src/window.rs#pub fn request_animation_frame`, `gpui:src/app.rs#pub fn reduce_motion`.
- **A8. GPUI stops drawing while a window is not visible** (macOS: covered, minimised, other Space,
  locked screen). Anything that waits for a frame (benchmarks, "first rows" timers) needs a
  wall-clock watchdog. Proof: `macos:src/window.rs#stop_display_link`, `probe:NOTES.md#Rendering stops when the window is not visible`.
- **A9. An unfocused window is capped at about 30 fps** by `WindowOptions::inactive_frame_interval`;
  set it to `None` for benchmark runs. Proof: `gpui:src/platform.rs#pub inactive_frame_interval`,
  `probe:src/main.rs#inactive_frame_interval = None`.
- **A10. Blocking work never runs on the foreground. A short one-shot job goes to the background
  executor; a long blocking read gets a thread of its own.** `cx.background_executor().spawn(async move { .. })`
  runs a `Send + 'static` future "to completion on a background thread" (macOS: a Grand Central
  Dispatch global queue; Windows: the system thread pool) and returns a `Task<R>` that a foreground
  `cx.spawn` task awaits before it updates the entity (read, never run: the probe used the executor
  only for timers). The source says nothing about how long a job may
  block a pool thread, so the long read of a `git` pipe uses what the probe used: a named `std::thread`
  that sends batches over a channel (A3). With `panic = "abort"` a panic on any thread ends the
  app, so that thread returns errors as values and sends them as a message. Proof:
  `gpui:src/executor.rs#Enqueues the given future to be run to completion on a background thread.`,
  `zed:crates/gpui_apple/src/dispatcher.rs#DispatchQueue::global_queue`, `windows:src/dispatcher.rs#TrySubmitThreadpoolCallback`,
  `probe:src/app.rs#.name("row-stream".into())`, `repo:Cargo.toml#panic = "abort"`.
- **A11. Send batches, not items; the foreground task appends a batch and notifies once.** A channel
  of batches (the probe: `futures::channel::mpsc::unbounded`, `unbounded_send` from the thread, `rx.next().await`
  in a `cx.spawn` task, `futures = "0.3"` in its manifest; the product has no `futures` dependency yet)
  is the model: the first batch at once so first rows can be drawn, the rest every few milliseconds. An
  unbounded channel has no back pressure, so batch size and interval are the throttle (the probe sent
  1,000 rows every 10 ms during scrolling and kept 94.3 % of frames within 1.5 refresh intervals against 95.5 %
  for plain scrolling; preliminary, loaded machine). `notify` does not draw: it marks the view and the
  window dirty, repeated notifies of one entity inside one effect cycle are deduplicated, and the window
  is drawn when the platform asks for a frame, once per request. Many batches between two frames cost
  as many appends and one draw. Which channel crate the product uses is an open point for the
  loading package. Proof: `probe:src/app.rs#futures::channel::mpsc::unbounded::<u32>()`,
  `probe:src/app.rs#while let Some(n) = rx.next().await`, `probe:Cargo.toml#futures = "0.3"`,
  `gpui:src/app.rs#if !self.pending_notifications.insert(*emitter)`,
  `gpui:src/window.rs#let should_draw = invalidator.is_dirty() || force_render;`,
  `probe:NOTES.md#| scroll-stream | 254 |`.
- **A12. Handle the view or the window being gone, and tell the producer to stop.** `WeakEntity::update`
  returns `Err` ("entity released") once the entity is gone, and `update` through a window handle
  returns `Err` ("window not found") for a closed window: leave the drain loop on `Err` (E7) and never
  `unwrap` these. Leaving drops the receiver, so the producer's next send fails and it should stop and
  kill its child process (the probe's thread returns when `unbounded_send` fails); a producer that waits
  long for output also checks a shared cancel flag (our suggestion). The window-taking `AsyncApp`
  methods return `Err` once the app is quitting; `AsyncApp::update_entity` does not check. Proof:
  `gpui:src/app/entity_map.rs#let entity = self.upgrade().context("entity released")?;`,
  `gpui:src/app.rs#result.context("window not found")`, `gpui:src/app/async_context.rs#bail!("app is quitting");`,
  `probe:src/app.rs#if tx.unbounded_send(n).is_err() || go_rx.recv().is_err() {`.

## 11. Text input (GPUI has none)

- **I1. There is no text input element.** Build one from `gpui:examples/input.rs`, which is
  Apache-2.0: keep its licence notice with any file derived from it (`probe:src/text_input-LICENSE-APACHE#Apache License`). `probe:src/text_input.rs` is the
  adapted version (700 lines) and shows what it takes; rewrite it test-first in the product.
- **I2. The pieces:** an entity implementing `EntityInputHandler` (text, selection, IME marked
  range, replace-in-range), a custom `Element` that calls `window.handle_input(&focus_handle,
  ElementInputHandler::new(bounds, entity), cx)` **in paint**, shaped text via `shape_line`, and actions
  (`Backspace`, `Left`, `SelectAll`, `Paste`..) bound inside a `"TextInput"` key context. Proof:
  `gpui:src/input.rs#pub trait EntityInputHandler`, `gpui:src/window.rs#pub fn handle_input`,
  `probe:src/text_input.rs#ElementInputHandler::new`.
- **I3. The input emits a typed event on change** (E6) and the parent reads `.read(cx).text()`.
  Clipboard: `cx.read_from_clipboard()` / `cx.write_to_clipboard(ClipboardItem::new_string(..))`.
  Proof: `probe:src/text_input.rs#ClipboardItem::new_string`.
- **I4. Tests type with `cx.simulate_input("text")` after clicking the input.** Proof:
  `probe:tests/interactions.rs#simulate_input`.
- **I5. Many inputs in one window share one key context; only the focused one gets a key.**
  Bindings resolve from the focused element upward, so bind once under `"TextInput"` and give
  every input `key_context` + `track_focus`. An action an input does not want (Enter, Up) must
  call `cx.propagate()` or it is swallowed. Focus-in listeners (`cx.on_focus_in`) run only from a
  draw and only for an active window, so do "on focus" work by comparing `is_focused(window)` in
  `render` with the value of the last draw; a test needs a frame after `window.focus` (a
  `simulate_*` call draws). Proof: `gpui:src/window.rs#self.focus_listeners`,
  `gpui:src/window.rs#pub fn focus(&mut self, handle: &FocusHandle`,
  `repo:crates/gitmedussa/src/shell/text_input/mod.rs#was_focused`.

## 12. macOS and Windows

- **W1. Renderers: Metal on macOS, DirectX 11 on Windows.** GPUI cannot tell you which; the Windows
  exe imports `d3d11`, so a machine needs a Direct3D 11 device at feature level 10.1 or higher
  (`windows:src/directx_devices.rs#D3D_FEATURE_LEVEL_10_1`). Proof: `windows:src/directx_renderer.rs#pub(crate) struct DirectXRenderer`,
  `gpui:src/window.rs#Currently returns None on Mac and Windows`.
- **W2. macOS builds without Xcode's `metal` compiler need the `runtime_shaders` feature of
  `gpui_platform`** (shaders then compile at run time; the probe did not measure what that costs). Proof:
  `gpuiplat:Cargo.toml#runtime_shaders`, `probe:NOTES.md#Toolkit`.
- **W3. Windows: link the C runtime statically** (`-C target-feature=+crt-static` in
  `.cargo/config.toml` for both Windows targets). Proof: `probe:.cargo/config.toml#crt-static`.
- **W4. Platform modifier: `cmd` on macOS, `ctrl` on Windows** (K3). Proof: `probe:src/text_input.rs#cmd-a`.
- **W5. The dark title bar on Windows is set through `DwmSetWindowAttribute`** after the window opens;
  GPUI sets it from the system theme only and may reset it. Compiled on Windows by CI, never seen
  running by a human yet. Proof: `probe:src/platform.rs#DwmSetWindowAttribute`,
  `windows:src/util.rs#DWMWA_USE_IMMERSIVE_DARK_MODE`.
- **W6. `window.window_handle()` (GPUI's `AnyWindowHandle`) clashes with
  `raw_window_handle::HasWindowHandle::window_handle`;** call the trait fully qualified. Proof:
  `probe:src/platform.rs#HasWindowHandle::window_handle(window)`.
- **W7. Headless tests run on `TestPlatform` on all three CI targets;** they do not exercise real
  rendering, OS input translation, the OS file drop or the drag preview's looks. Proof: `probe:NOTES.md#The test-first behaviour`, "Windows and CI rounds".

## 13. Performance and memory (the project's first priority)

- **F1. Budgets: first rows under 300 ms warm, idle memory under 100 MB, 100,000 commits.** The
  probe, measured by the final harness (run `mac-20261201-2258`), had first rows at a median 215 ms
  (max 235 ms) and idle memory at most 93.9 MB by `footprint`: about 6 MB of headroom for the whole
  product, so every cache is a decision. It missed the frame-timing marks. Proof:
  `repo:docs/project/iteration-process.md#Speed gates and the benchmark`, `repo:docs/research/ui-toolkit-probe-results.md#Pass: max 93.9 MB`.
- **F2. Idle must draw nothing.** No timers that `notify` on a loop, no permanent
  `request_animation_frame`, no blinking cursor without a stop. Proof: `probe:NOTES.md#"idle" when GPUI draws nothing`.
- **F3. Never build per-frame `String`s or `Vec`s for rows you do not draw** (L4, R5), and do not
  clone data into closures per row (clone an `Rc`/`SharedString`, not the data). Proof: `probe:NOTES.md#copies nothing`.
- **F4. Start-up path: no work before `open_window` that the first frame does not need, and nothing
  between the open and the wiring after it** (S9). Load the repository in a background task and
  stream rows in (A3). In the probe's own early debug run (a
  breakdown from the superseded preliminary numbers, taken on a locked screen, so indicative only):
  snapshot load 7 ms, GPUI launch 73 ms, `open_window` 184 to 219 ms (Metal setup, shaders compiled
  at run time). Proof: `probe:NOTES.md#Start-up breakdown`.
- **F5. Cap what you hold:** a 100,000-row list is fine, 100,000 shaped text layouts are not (let
  `uniform_list` shape only visible rows). Diffs: shape only visible characters of very long lines
  (monospace slice from one measured `advance`). Proof: `probe:NOTES.md#shapes only the characters that can be on screen`.
- **F6. Measure with the project benchmark, in release, on a visible window,** not by feel (A8).
  `debug_selector` data exists only in debug builds (X4), so UI tests and benchmarks are different runs. Proof:
  `probe:NOTES.md#Bench numbers below were only taken with the window visible`.

## 14. Anti-patterns the probe ran into

| Do not | What happened | Do instead |
|---|---|---|
| `KeyBinding::new("secondary-a", ..)` | run-time panic `InvalidKeystrokeError` | K3 |
| `KeyBinding::new(&format!(..), ..)` | borrow error, string must be `'static` | K2 |
| wrap `cx.listener(..)` in a helper closure | lifetime errors | R3 |
| `flex_shrink()` / assuming Tailwind names | compile error, `flex_shrink(f32)` | R7 |
| `on_scroll_wheel` | deprecated | M8 |
| `on_mouse_down_out` alone to close a menu with a submenu | submenu click counts as outside | ignore presses inside the submenu's recorded bounds, or a backdrop (M3) |
| call `window.window_handle()` with `raw_window_handle` imported | ambiguous method | W6 |
| hold `&self.rows` while building elements, or read bench state while mutating it | borrow checker | fill a buffer first, then read it (L4) |
| hover handler written for top-level entries reused on submenu entries | click fell through to the backdrop (found by a test) | separate flag per level; test it |
| wait for a frame in a hidden window | no frames, run never ends | A8 watchdog |
| `debug_bounds` in a release or non-`test-support` build | returns `None` | X4 |

## 15. Testing

- **X1. UI behaviour is tested headless with `#[gpui::test]` and `TestAppContext`: real element
  tree, layout, hit-testing, hover, drag threshold, drop dispatch, key resolution and actions run;
  only the GPU, the OS event translation and real fonts do not.** Seeds, iterations and parking
  failures: the `gpui-test` skill (read its `PINNED-VERSION-NOTES.md` too). Proof: `gpui:src/app/test_context.rs#pub fn add_window_view`,
  `probe:tests/drag_drop.rs#gpui::test`.
- **X2. Test-first means a stub that compiles and a test that fails for the right reason, committed
  red, then the implementation with the test unchanged.** The probe's drag test did exactly that
  (`probe:NOTES.md#The test-first behaviour`). The pattern, with code, is in
  [reference/testing-pattern.md](reference/testing-pattern.md).
- **X3. Give views small read accessors for tests** (`selected()`, `drop_menu_rows()`,
  `context_menu_open()`), and tag elements with `.debug_selector(|| "row-2".into())` so the test
  clicks where the element really is (`cx.debug_bounds("row-2")`). Proof:
  `gpui:src/elements/div.rs#fn debug_selector`, `probe:tests/interactions.rs#debug_bounds`.
- **X4. Selectors are recorded only in debug builds with the `test-support` feature** (otherwise
  `debug_bounds` returns `None`). Run UI tests with plain `cargo test`, never `--release`. Proof:
  `gpui:src/elements/div.rs#Selectors are only recorded in debug builds`.
- **X5. Drive input with `simulate_mouse_down/move/up`, `simulate_click`, `simulate_keystrokes("down
  escape")`, `simulate_input("abc")`, `simulate_event(FileDropEvent::..)`.** A drag needs a press, a
  move of more than 2 px, a move to the target, a release. Hover needs a `simulate_mouse_move`.
  `simulate_keystrokes` parses with the host OS, so `secondary-` works there, and it runs the
  executor until parked. Proof: `gpui:src/app/test_context.rs#pub fn simulate_keystrokes`,
  `probe:tests/drag_drop.rs#simulate_mouse_move`.
- **X6. After building a window call `cx.run_until_parked()`** (`add_window_view` already does it once;
  the test context's `add_window*` still open synchronously). A window from `cx.open_window(..)` exists
  only once its task has run: await it, run the scheduler, or use the product's `open_now` test helper,
  which runs that one task and asserts nothing else ran first
  (`reference/testing-pattern.md`). After time-dependent code advance the
  clock first (`cx.executor().advance_clock(d)`), then `run_until_parked()` (see `gpui-test`
  `PINNED-VERSION-NOTES.md`, items 1 and 2). Proof: `gpui:src/executor.rs#pub fn advance_clock`.
- **X7. Pure logic (graph layout, parsing, git output) is tested without GPUI at all;** only code that
  needs elements, focus or input goes through `TestAppContext`. Keep views thin so most code is the first kind. Proof: the probe's data layer is its own crate,
  `probe:Cargo.toml#probe-core`.
- **X8. Scale factor, painted quads and the folder picker are testable; paths and the look on a
  screen are not.** The test window starts at scale 2.0 and `cx.simulate_scale_factor_change(1.5)` (on
  `VisualTestContext`) changes it and keeps the logical bounds, so test the pure geometry (P10) at 1,
  1.25, 1.5, 1.75 and 2. With the `test-support` feature, `window.painted_quads()` returns the quads of
  the last drawn frame, bounds in device pixels after snapping (P9) and not yet clipped, so a test can
  check lane and row quads at fractional scales; Zed's own tests use it, we have not.
  `window.painted_underlines()` is the same for underlines. Paths cannot be read back with
  `test-support` alone (the scene accessor needs `bench-support`), and `window.render_to_image()` needs
  a headless renderer the test platform does not set up by default. What a curve looks like is looked
  at by a person. The picker is O2. Proof: `gpui:src/platform/test/window.rs#scale_factor: 2.0,`,
  `gpui:src/app/test_context.rs#pub fn simulate_scale_factor_change`, `gpui:src/window.rs#pub fn painted_quads(&self) -> Vec<Quad>`,
  `gpui:src/window.rs#pub fn rendered_scene(&self) -> &Scene`,
  `gpui:src/platform/test/window.rs#render_to_image not available: no HeadlessRenderer configured`.

## 16. Operating-system dialogs and menus

- **O1. The folder picker is `cx.prompt_for_paths(PathPromptOptions { files: false, directories: true,
  multiple: false, prompt: None })`, which returns at once with a oneshot receiver.** Await it in a
  `cx.spawn` task. The value is `Result<Result<Option<Vec<PathBuf>>>, Canceled>`: the outer error is a
  dropped sender, the inner error a platform failure, `None` the user cancelling, `Some(paths)` the
  choice. Handle all four and never `unwrap`. macOS shows an `NSOpenPanel` with `canChooseDirectories`;
  Windows an `IFileOpenDialog` with `FOS_PICKFOLDERS` when `directories` is set, and it cannot mix files
  and folders. The result is a folder, not yet a repository: ask the Git layer. Modal behaviour and
  where the dialog opens were not read; the native dialogs were never run. Proof: `gpui:src/app.rs#pub fn prompt_for_paths(`,
  `gpui:src/platform.rs#pub struct PathPromptOptions`, `macos:src/platform.rs#panel.setCanChooseDirectories(options.directories);`,
  `windows:src/platform.rs#dialog_options |= FOS_PICKFOLDERS;`.
- **O2. Test the picker without a dialog.** After the code asked (if it asks inside a task, call
  `cx.run_until_parked()` first), `cx.did_prompt_for_paths()` is true;
  `cx.simulate_path_prompt_response(|options| Some(vec![path]))` answers it (`None` is cancel; more
  than one path for a non-multiple prompt panics), then `cx.run_until_parked()` lets the awaiting task
  run (X6). Proof: `gpui:src/app/test_context.rs#pub fn simulate_path_prompt_response`,
  `gpui:src/app/test_context.rs#async fn test_simulate_path_prompt_response`.
- **O3. macOS menu bar: `cx.set_menus([Menu::new("gitMedussa").items([MenuItem::action("Open...", Open), ..])])`.**
  Each `Menu` is a top-level menu; items are `MenuItem::action`, `separator()`, `submenu(..)`,
  `os_action(.., OsAction::Copy)`; `.checked(b)` and `.disabled(b)` are plain flags, so call `set_menus`
  again when they change (the example does). A menu named "Window" becomes the system window menu. A
  chosen item runs `cx.dispatch_action`: through the active window's focus tree, or, with no active
  window, straight to the global handlers registered with `cx.on_action(|a: &A, cx| ..)` (the
  example's Quit; they run at the end of the bubble phase). Bind keys before
  `set_menus`, which passes the keymap to the backend (how it shows shortcuts was not read). Read,
  never run here. Proof:
  `gpui:src/app.rs#pub fn set_menus(`, `macos:src/platform.rs#fn create_menu_bar`, `macos:src/platform.rs#if menu_config.name == "Window"`,
  `gpui:src/platform/app_menu.rs#cx.dispatch_action(action)`, `gpui:examples/set_menus.rs#set_app_menus(cx);`.
- **O4. On Windows `set_menus` draws no menu bar.** The Windows backend stores the list and returns it
  from `cx.get_menus()`; no code in `gpui_windows` builds a native menu, and the menu-action callback
  is called only for jump-list (dock) entries. A menu bar on Windows is ours to draw with elements,
  from the same action list, so keep the menu data in one place both backends read. Nothing here was run
  on Windows. Proof: `windows:src/platform.rs#*self.inner.state.menus.borrow_mut() = menus.into_iter().map(|menu| menu.owned()).collect();`,
  `windows:src/platform.rs#fn handle_dock_action_event`, `gpui:src/app.rs#pub fn get_menus(&self)`.
