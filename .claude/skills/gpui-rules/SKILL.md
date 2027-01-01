---
name: gpui-rules
description: Rules for writing GPUI code in gitMedussa, checked against the exact GPUI the product pins. Load before any work on GPUI views, elements, state and entities, async or background work, input, key bindings, mouse and drag and drop, lists, custom painting or GPUI tests in this repository.
---

# GPUI rules for gitMedussa

GPUI has a short guide and rustdoc; beyond those its source is the documentation. These rules were
each checked against the source of the commit this product pins (T1), and each one points at where it
is proven. If a rule and the source disagree, the source wins; fix the rule. "Changed at the
2026-12-29 pin" marks what an older test, note or web page still says differently.

**Citation key** (every backticked `<prefix>:<path>#<symbol>` is a real place; `check-citations.py` in
this folder re-checks all of them):

- `gpuirepo:` is the root of the GPUI checkout at the pin and `gpui:` is its `crates/gpui/`;
  `gpuiplat:`, `gpuimacros:`, `macos:`, `windows:`, `apple:`, `direct:`, `scheduler:` are its
  `crates/gpui_platform/`, `gpui_macros/`, `gpui_platform_macos/`, `gpui_platform_windows/`,
  `gpui_platform_apple/`, `gpui_renderer_d3d11/`, `gpui_scheduler/`; `repo:` is this repository's root.
- `probe:` is `spikes/probe-gpui/` in this repository. `spikes/` is frozen reference code: read it,
  prove a rule with it, but do not copy it into the product (rewrite test-first).
- `NOTES` is `spikes/probe-gpui/NOTES.md`.

Companion files: [testing pattern](reference/testing-pattern.md) (how we write UI tests),
[source map](reference/source-map.md) (what to read first in GPUI), [verification
log](reference/verification-log.md) (corrections to the probe's notes, dropped rules, how this was
checked). Tests of GPUI behaviour: also load the `gpui-test` skill and its `PINNED-VERSION-NOTES.md`.

## 1. Where the truth is

- **T1. The pin is GPUI commit `8033604e6b36262fd4548998ff5d0091d824ff37` (2026-12-29) of
  `github.com/zed-industries/gpui`.** Depend on `gpui` and `gpui_platform` by git `rev`, both the same,
  never by version: these rules hold for that commit only. Cargo rejects two different copies of
  `gpui` in one build. Changed at the 2026-12-29 pin: GPUI left the Zed repository for one of its own on
  2026-12-09. The old pin was Zed commit `0b8d056` (2026-12-05); the probe is still on Zed's `7ac54b3`.
  Crates were renamed on the way: `gpui_macos` is `gpui_platform_macos`, `gpui_windows` is
  `gpui_platform_windows`, `gpui_apple` is `gpui_platform_apple` and `gpui_renderer_metal`, `scheduler`
  is `gpui_scheduler`. Proof: `repo:Cargo.toml#rev = "8033604e6b36262fd4548998ff5d0091d824ff37"`,
  `gpui:Cargo.toml#links = "gpui"`.
- **T2. Read the source locally, not from the web.** It is at
  `~/.cargo/git/checkouts/gpui-*/8033604*/` (any cargo build of the pin puts it there). A `zed-*`
  folder next to it is an older pin: do not read that one. Web pages, blog posts and community skills
  describe other versions; use them only as a topic list. Proof:
  `gpuirepo:Cargo.toml#"crates/gpui_platform_macos"`.
- **T3. Read in this order:** the repository's own guide, `docs/src/concepts/` (`entities.md`,
  `contexts.md`, `actions.md`, `focus.md`, `async.md`, `views-elements.md`, `testing.md`), then the
  example nearest to your task (`reference/source-map.md`), then the rustdoc on the element or method
  itself. The guide describes the pin, but it is short: where it and the source disagree, the source
  wins. Changed at the 2026-12-29 pin: `gpui:docs/contexts.md` and `gpui:docs/key_dispatch.md` are now
  only pointers to the website. Proof: `gpuirepo:docs/src/concepts/contexts.md#Use the inner`,
  `gpuirepo:docs/src/concepts/entities.md#Break reference cycles with`.
- **T4. No `[patch.crates-io]` is needed on macOS or Windows.** GPUI names its `async-task` fork as a
  direct git dependency, which a git dependency does inherit; the fork of `calloop` (Linux only) that
  the old pin needed is no longer used. Changed at the 2026-12-29 pin: before it, the workspace had to copy Zed's patch entries.
  Do not add them back. Proof: `gpuirepo:Cargo.toml#async-task = { git = "https://github.com/Veykril/async-task"`,
  `gpuirepo:crates/gpui_platform_linux/Cargo.toml#calloop = "0.14.3"`.
- **T5. `test-support` is a dev-dependency only.** Reason: it must not reach the release graph (our
  choice: GPUI itself allows it in production). Proof: `repo:crates/gitmedussa/Cargo.toml#features = ["test-support"]`,
  `probe:NOTES.md#Toolkit`.
- **T6. Do not use Zed's `ui`/`editor` crates, and do not add `gpui-component`.**
  Reason: Zed's crates need Zed's theme and settings globals (`probe:NOTES.md#What was used`), and since
  the 2026-12-29 pin they live in another repository than GPUI and are not in our checkout.
  The maintainer decided on 2026-12-04 that UI parts are built by us on plain `gpui`
  (`repo:docs/decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md`); these rules cover
  plain `gpui` only.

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
  `open_window_sync` is private. Called in the `run` closure, the open runs on the next turn of
  the main thread's queue, right after the closure returns. Dropping the task while it is pending
  cancels the open; the task fails when the platform cannot make a window or the app is quitting.
  The build closure must be `'static`. Keep the root view's constructor and first `render` cheap:
  they are on the start-up path (budget: F1). Proof:
  `gpui:src/app.rs#Dropping a pending task cancels the request`, `gpui:src/app.rs#fn open_window_sync<V`,
  `gpui:src/app.rs#allow a window to draw at least once before returning`.
- **S4. Build the root view inside the `open_window` closure and focus it there**
  (`window.focus(&handle, cx)`), then `cx.activate(true)`. Reason: key bindings are dispatched from the
  focused element, so something must hold focus (K4). Proof: `probe:src/main.rs#window.focus(&view.focus_handle(cx), cx)`,
  `gpui:src/window/focus.rs#pub fn focus(&mut self, handle: &FocusHandle`.
- **S5. `WindowOptions::window_bounds` is the window's frame, title bar included; what you lay out in is
  smaller.** `Bounds::centered(None, size(px(w), px(h)), cx)` centres a frame of that size (cut to the
  display's usable area when it is larger). With the system's title bar the content is lower by the
  title bar's height, and on Windows also smaller by the thin visible border (1 device pixel at 100 %; on
  Windows 11 it grows with the display's scale). `Window::bounds` and
  `window_bounds` are the frame too; `Window::viewport_size` is the content, and `Window::resize`
  takes a content size. To get a content size, ask the system before the open how much its frame adds
  and put that into the bounds, as the product does (`NSWindow` on macOS, `AdjustWindowRectExForDpi` on
  Windows). Do not rely on a resize after the open: it shows a frame of the wrong size first (the product
  keeps one on Windows as a safety net). Changed at the 2026-12-29 pin: before it, the open took these
  bounds as the content on both systems, and on Windows `Window::bounds` returned the content too. Test
  windows have no frame, so no test sees the difference. Proof: `gpui:src/platform.rs#pub fn centered(display_id: Option<DisplayId>`,
  `macos:src/window.rs#contentRectForFrameRect: window_rect`, `windows:src/window.rs#fn place_requested_frame`,
  `gpui:src/window.rs#macOS: the outer frame, including a native titlebar`,
  `gpui:src/window.rs#Windows: the visible frame, including a native titlebar`,
  `windows:src/window.rs#fn visible_frame_thickness`,
  `repo:crates/gitmedussa/src/window_frame.rs#pub fn make_room`, `repo:crates/gitmedussa/src/lib.rs#fn keep_content_size`.
- **S6. Release builds on Windows need `windows_subsystem = "windows"`** or a console window opens.
  Proof: `repo:crates/gitmedussa/src/main.rs#windows_subsystem`.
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
  `window.window_handle().downcast::<V>()` (W6). Awaiting the open task (the obvious
  way) runs the rest one more turn later, as a separate entry in the main queue, where a frame can
  come first. The defer runs before effects queued after it in that update (the window's appearance
  callback, effects of the first draw), not after all of them. Run by the product's tests on the
  test platform, never timed on a screen. Proof: `gpui:src/app.rs#cx.try_update(|cx| cx.open_window_sync(options, build_root_view))?`,
  `gpui:src/app.rs#fn finish_update(&mut self)`, `gpui:src/app.rs#cx.windows.get_mut(id).unwrap().replace(Box::new(window));`,
  `gpui:src/window.rs#pub fn downcast<T: 'static>(&self) -> Option<WindowHandle<T>>`, `repo:crates/gitmedussa/src/main_window.rs#pub(crate) fn when_opened`.

## 3. Entities, contexts, ownership

- **E1. State lives in the `App`; you hold handles.** `cx.new(|cx| State{..})` returns an
  `Entity<T>`; read with `.read(cx)` / `.read_with`, change with `.update(cx, |t, cx| ..)`. A view is
  an entity that implements `Render`. Proof: `gpuirepo:docs/src/concepts/entities.md#An entity is a value of type`.
- **E2. Never update an entity from inside its own update** (or read it while it is updated): GPUI
  panics. Reason: the entity is leased out. Defer the second step with `cx.defer(..)` /
  `window.defer(..)` or restructure. Proof: `gpui:src/app/entity_map.rs#double_lease_panic`.
- **E3. Inside a closure use the closure's `cx`, never the outer one** (two borrows of the app).
  Naming both `cx` makes the compiler pick the right one. Proof:
  `gpuirepo:docs/src/concepts/contexts.md#The outer`, `gpuirepo:docs/src/concepts/contexts.md#is already borrowed by the update call`.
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
  `gpuirepo:docs/src/concepts/entities.md#handles to each other, both stay alive`.
- **E8. Child views can be cached with `entity.cached(style)`:** the subtree is reused until that
  entity, or a view inside it, notifies. It needs a definite size. It is also drawn again when its bounds,
  content mask, text style, rem size or opacity change, and always after `window.refresh()`, which GPUI
  itself calls, among others, on a focus change, on a press on a clickable element, during a drag, when the
  user goes from mouse to keyboard or back, and when the pointer enters or leaves the window. Mouse listeners
  painted by a reused subtree stay alive with it. Not exercised by the probe; measure before relying on it. Proof: `gpui:src/view.rs#pub fn cached(self, style: StyleRefinement) -> ViewElement<Entity<T>>`,
  `gpui:src/window/replay.rs#&& !window.dirty_views.contains(&entity_id)`,
  `gpui:src/window.rs#pub fn refresh(&mut self)`.

## 4. Rendering and elements

- **R1. `render` runs on every draw of the window for every view that is not cached: keep it to
  building elements.** No I/O, no parsing, no sorting 100,000 things. Compute in `update` or
  listeners, store the result, draw it. Reason: a draw re-renders the whole uncached tree and the
  budget is 8.3 ms at 120 Hz (the probe missed the 95%-on-time mark, `repo:docs/research/ui-toolkit-probe-results.md#Fail: 85.96 to 88.83%`).
  Proof: `gpui:src/view.rs#let mut element = render(window, cx);` (the uncached branch of `request_layout_view`).
- **R2. Give an element `.id(..)` before using `on_click`, `on_hover` (stateful handlers), drag or
  scroll tracking.** `id` turns a `Div` into `Stateful<Div>`. Proof:
  `gpui:src/elements/interactivity.rs#pub trait StatefulInteractiveElement`.
- **R3. Handlers that need view state use `cx.listener(|this, event, window, cx| ..)`.** Write the
  `cx.listener(..)` call inline at the `.on_*` site. A helper closure that takes `cx` as an argument
  and returns the listener fails with "lifetime may not live long enough", on edition 2021 and on
  2024; one that uses the `cx` around it compiles on both. Proof: `gpui:src/app/context.rs#pub fn listener<E`,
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
  `gpui:src/geometry.rs#impl From<Pixels> for f32`, `probe:src/app.rs#f32::from(ev.event.position.x`.
- **R9. A function that takes `cx` (or any reference) and returns `impl IntoElement` borrows it for as
  long as the element is held, unless it says `+ use<>`.** That is edition 2024, which the product is on;
  on 2021 it did not borrow. So `let a = row(cx); let b = row(cx);` or a `cx.listener(..)` after
  `let a = row(cx);` fails with "cannot borrow `*cx`". Write `-> impl IntoElement + use<>` on a function
  whose callers keep the result while they use `cx` again; one whose result goes straight into `.child(..)`
  needs nothing. `use<>` must name the function's type parameters, and an argument written `impl Fn(..)`
  has no name to give: make it a named parameter, or return `AnyElement`. Proof: `repo:Cargo.toml#edition = "2024"`,
  `repo:crates/gitmedussa/src/overlay/menu_view.rs#Option<impl IntoElement + use<>>`,
  `gpui:src/profiler.rs#-> impl Drop + use<>`.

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
  `gpui:src/elements/interactivity.rs#pub fn set_offset(&self, position`, `probe:src/app.rs#.track_scroll(&self.graph_scroll)`.
- **L7. There is no scrollbar element in `gpui`.** The product has its own, in
  `repo:crates/gitmedussa/src/graph/scrollbar_view.rs#pub fn scrollbar_named` (L9 to L12). Proof: no
  element of that kind among the modules in `gpui:src/elements/mod.rs#mod uniform_list;`.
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
  `max_offset` and `bounds` are zero. The wheel handler clamps to the range of the last frame, and
  notifies only when the offset really changed: a wheel at an end stop draws nothing. (Changed at the
  2026-12-29 pin: it used to store its delta unclamped and always notify, so `render` could see an
  overshoot after a wheel.) An `offset()` read in `render` can still be out of range: `set_offset`
  stores its value unclamped, and the content or the viewport may have shrunk since the last prepaint.
  So keep clamping what you read to `-max_offset()..0`, as the product's `thumb` does. A canvas that
  comes after the list in the same parent sees this frame's values in its own prepaint (tree order;
  the product's scrollbar reads them there). `set_offset` does not notify: call `cx.notify()` after it.
  Proof: `gpui:src/elements/interactivity.rs#if *scroll_offset != old_scroll_offset {`,
  `gpui:src/elements/interactivity.rs#scroll_handle_state.max_offset = scroll_max;`,
  `gpui:src/elements/interactivity.rs#scroll_offset.y = scroll_offset.y.clamp(-scroll_max.y, PrecisePixels::ZERO);`,
  `gpui:src/elements/interactivity.rs#*state.offset.borrow_mut() = position.map(PrecisePixels::from);`,
  `repo:crates/gitmedussa/src/graph/scrollbar.rs#let scrolled = (-offset).clamp(0., max_offset);`,
  `repo:crates/gitmedussa/src/graph/scrollbar_view.rs#let thumb = current_thumb(&prepaint_handle`.
- **L10. A hand-built scrollbar is one `canvas` after the list; thumb and drag come from L9's
  numbers.** Thumb length is `track * viewport / (viewport + max_offset.y)` with a minimum; thumb top is
  `(track - thumb) * -offset.y / max_offset.y`. While dragging, each move sets `offset.y` to
  `-max_offset.y * (pointer - track top - grab) / (track - thumb)`, with the pointer term clamped to the
  track, then notifies; `grab` is where inside the thumb the press landed. At 100,000 rows the thumb
  sits at its minimum length, so map to pixels, not to row numbers. Draw no thumb when `max_offset.y`
  is zero or the thumb would not fit the track, or the formulas divide by zero. A wheel delta becomes
  pixels with `event.delta.pixel_delta(line_height, viewport_size)`: the second argument is new at the
  2026-12-29 pin, for deltas counted in pages (M8). The product runs these formulas and tests them;
  reuse its functions. (Up to the old pin this rule leaned on Zed's `ui` crate, which is no longer in the
  checkout.) Proof: `repo:crates/gitmedussa/src/graph/scrollbar.rs#pub fn thumb(track: f32, viewport: f32, max_offset: f32, offset: f32)`,
  `repo:crates/gitmedussa/src/graph/scrollbar.rs#pub fn offset_for_pointer(`,
  `gpui:src/interactive.rs#pub fn pixel_delta(`, `gpui:src/elements/uniform_list.rs#pub struct UniformListScrollHandle`.
- **L11. A drag keeps its listener for the whole drag, listens in the capture phase, and ends on any
  mouse up.** Listeners registered in paint see every mouse event of their type in both phases (P11).
  The product's scrollbar listens for moves and the release in `DispatchPhase::Capture`, whether or not
  the pointer is over it, and calls `cx.stop_propagation()` on the press and the release it uses, not on the
  moves: other listeners still get those. Move events keep coming when the pointer leaves the window with
  the button held: on Windows the backend calls `SetCapture` on button down and `ReleaseCapture` on button up; macOS handles `mouseDragged:`
  (not verified: that macOS keeps delivering them outside the window). `window.capture_pointer(hitbox.id)` exists, but all
  it does is make `is_hovered` true for that hitbox until the next mouse up, when it releases itself; it
  routes nothing, and every other listener still gets the events. We do not
  use it. Proof: `gpui:src/window.rs#if window.captured_hitbox == Some(self) {`,
  `repo:crates/gitmedussa/src/graph/scrollbar_view.rs#if phase != DispatchPhase::Capture {`,
  `windows:src/window/events.rs#unsafe { SetCapture(handle) };`, `macos:src/window.rs#sel!(mouseDragged:)`,
  `gpui:src/window.rs#pub fn capture_pointer`.
- **L12. `uniform_list` has no autoscroll while dragging; build it from frames.** `request_autoscroll`
  is consumed only by `List`, and moves stop arriving when the pointer rests outside the list, so a move
  handler alone cannot keep scrolling. Our plan, not run: each move during the drag stores a speed
  from how far the pointer is above or below the viewport; while the speed is not zero `render`
  adds `speed * elapsed` (not a fixed step) to the offset (L9) and calls
  `window.request_animation_frame()` (A7); mouse up sets the speed to zero, so idle stays idle. Take
  the time from `cx.background_executor().now()`, not `Instant::now()`, so a test can advance the fake
  clock (X6). Proof: `gpui:src/executor.rs#Returns monotonic time, using the virtual clock in tests.`,
  `gpui:src/window.rs#pub fn request_autoscroll`, `gpui:src/elements/list.rs#window.take_autoscroll();`,
  `gpui:src/window.rs#pub fn request_animation_frame`.
- **L13. Horizontal scroll next to a `uniform_list` uses `Unconstrained`, and the content width is
  the width of one measured item.** `.with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)`
  turns x scrolling on. The content is as wide as the item picked by `with_width_from_item` (default 0;
  L8), and a row is offered only the list width plus the current x offset, so give rows an explicit
  width (`.w(px(content))`) rather than relying on stretching. The x offset is clamped to
  `-max_offset.x..0` and reset to 0 when the content fits. Anything outside the list, such as a column
  header, must be shifted by `offset().x` in `render`, clamped to `-max_offset().x..0` first (L9):
  the raw value can be out of range when the content or the list became narrower, and the rows are
  clamped in prepaint. Read, never run: neither the probe nor any test found exercises this. Proof:
  `gpui:src/elements/uniform_list.rs#pub fn with_horizontal_sizing_behavior`,
  `gpui:src/elements/uniform_list.rs#padded_bounds.size.width.max(longest_item_size.width)`,
  `gpui:src/elements/uniform_list.rs#padded_bounds.size.width + offset.x.abs()`,
  `gpui:src/elements/uniform_list.rs#scroll_offset.x = PrecisePixels::ZERO;`.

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
  `gpui:src/path.rs#pub fn curve_to(&mut self, to`, `gpui:src/window.rs#pub fn paint_path`,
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
  did not change frame times; preliminary and noisy runs on the probe's older GPUI, not repeated with the
  final harness nor at this pin); do
  not optimise the painting before profiling the row layout. Proof:
  `probe:NOTES.md#The lanes are not the cost`.
- **P9. Layout and quads are snapped to whole device pixels; paths are not.** Layout rounds authored
  lengths and then every element's edges in device space (ties toward zero), and a list row's
  fractional offset is snapped too, so the `Bounds` a `canvas` gets start and end on whole device
  pixels. `paint_quad` then rounds each of its four edges again, one by one: the device width is
  `round(right) - round(left)`, a fill thinner than one device pixel can round to nothing, and only
  border and underline widths have a one-pixel minimum. Corner radii that fit the authored size are cut to fit the
  snapped one. `paint_path` has no snapping step, so curves are anti-aliased wherever they fall. Traced by reading, never seen on a screen; a test can
  read the snapped quads back (X8). Proof:
  `gpui:src/taffy.rs#Post-layout edge snapping`, `gpui:src/taffy.rs#outer_origin.map(round_half_toward_zero)`,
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
  live until what painted them is drawn again (each frame, or longer inside a cached view, E8), and are
  called for every event of that type in both phases, so test
  `phase == DispatchPhase::Bubble && hitbox.is_hovered(window)` first, as `div` does. Find which lane, node or
  chip was hit with a pure function of `ev.position - bounds.origin` and the layout data the painting
  used (X7): a hit test walks every hitbox of the frame, so do not insert one per lane or chip. The
  hitbox is clipped by the content mask in force (the list's). If a whole row reacts, put `on_click` or
  `on_mouse_down` on the row `div` (R2) and use the canvas only for the position. Read, never run: the
  probe has no hitbox of its own. Proof:
  `gpui:src/window.rs#pub fn insert_hitbox`, `gpui:src/window.rs#pub fn on_mouse_event<Event: MouseEvent>`,
  `gpui:src/elements/interactivity.rs#&& hitbox.is_hovered(window)`, `gpui:src/window.rs#self.records.hitboxes_rev(|hitbox| {`,
  `gpui:src/window.rs#let bounds = hitbox.bounds.intersect(&hitbox.content_mask.bounds);`.
- **P12. Hover and cursor of a painted cell are yours to wire.** `hitbox.is_hovered(window)` in paint is
  this frame's answer (the hit test is redone after every prepaint, so rows moving under a still pointer
  update), but it is false while the last input was the keyboard, when an `.occlude()` hitbox is in
  front, and, since the 2026-12-29 pin, while the pointer is outside the window. Nothing redraws when
  hover changes: keep the hovered cell in the view, set it from a `MouseMoveEvent` listener through a `WeakEntity` (E7), and `cx.notify(view_id)` only when it
  changed (E4); `div` does the same with `window.current_view()`, which you take in paint. Cursor:
  `window.set_cursor_style(CursorStyle::PointingHand, &hitbox)` in paint; the last request whose hitbox is
  hovered wins. Read, never run. Proof: `gpui:src/window.rs#self.rendered_frame.records.prepare_native_view_hitboxes();`,
  `gpui:src/window.rs#fn pointer_hit_test`,
  `gpui:src/window.rs#if window.last_input_was_keyboard() {`, `gpui:src/elements/interactivity.rs#hover_state.borrow_mut().element = hovered;`,
  `gpui:src/window.rs#pub fn set_cursor_style(&mut self, style: CursorStyle, hitbox: &Hitbox)`,
  `gpui:src/window.rs#pub fn current_view(&self) -> EntityId`, `gpui:src/platform.rs#PointingHand`.

## 7. Styling, fonts, icons

- **Y1. Keep colours as tokens in one module** (`0xRRGGBB` constants and `c(hex)`, `ca(hex, alpha)`
  helpers) taken from the approved mockup, not literals scattered in views. Proof:
  `probe:src/theme.rs#pub fn ca`, `gpui:src/color.rs#pub fn rgb`.
- **Y2. Embed fonts with `include_bytes!` and name them with `.font_family("Inter")`.** Fonts cost
  binary size (6 files = 2.2 MB of 15 MB in the probe). On macOS the `font-kit` feature of
  `gpui_platform` is required or no glyphs are drawn. Proof: `probe:src/fonts.rs#include_bytes!`,
  `gpuirepo:docs/src/installation.md#Required to draw text glyphs.`.
- **Y3. Icons are SVGs served by an `AssetSource` and drawn with `svg().path("icons/x.svg")`;
  draw them with `stroke="black"` and colour them with `.text_color(..)`.** Proof:
  `gpui:src/elements/svg.rs#pub fn path`, `probe:src/fonts.rs#impl AssetSource for Icons`.
- **Y4. State styles: `.hover(|s| s.bg(..))`, `.cursor_pointer()`, `.cursor_col_resize()`,
  `.shadow_lg()`, `.rounded(px(..))`, `.text_size(px(..))`, `.line_height(px(..))`.** A key press takes
  the whole hover style away until the next mouse move, press or release (since the 2026-12-29 pin its text colour and
  size too, not only its background). Proof:
  `gpui:src/elements/interactivity.rs#Layout runs before there is a hitbox, so it has to ignore hover after a key`,
  `gpui:src/elements/interactivity.rs#fn hover(`, `gpuimacros:src/styles.rs#fn cursor_col_resize`.

## 8. Actions, key bindings, focus

- **K1. Declare actions with `actions!(namespace, [A, B])` and bind with
  `cx.bind_keys([KeyBinding::new("down", SelectNext, Some("Graph"))])`.** The third argument is the
  key context. Bind once at start-up, and in tests. Proof: `gpui:src/action.rs#macro_rules! actions`, `probe:src/app.rs#pub fn bind_keys`.
- **K2. `KeyBinding::new` takes a `&'static str`:** a literal, not `&format!(..)`. Reason: it panics on
  a bad string at run time (`InvalidKeystrokeError`), so every binding needs a test run. Since the
  2026-12-29 pin a dash after the key (`"ctrl-k-"`) is such a bad string; before, it was read as the dash
  key without the `k`. Proof:
  `gpui:src/keymap/binding.rs#pub fn new<A: Action>(keystrokes: &'static str`,
  `gpui:src/platform/keystroke.rs#if component.is_empty() && next.is_empty() && source.ends_with('-') {`.
- **K3. Modifiers in key strings are `ctrl alt shift cmd fn` (`super`, `win` are aliases of `cmd`).
  `secondary-` is NOT accepted by `KeyBinding::new`.** Use `cfg(target_os = "macos")` to pick `cmd-`
  or `ctrl-` (the probe), or build the binding with `KeyBinding::load(.., cx)`, which resolves
  `secondary-` (read in the source, not run by us). Key names are lower case: `escape`, `pageup`,
  `pagedown`, `home`, `end`, `backspace`. Proof: `gpui:src/platform/keystroke.rs#eq_ignore_ascii_case("secondary")`,
  `probe:src/text_input.rs#cfg(target_os = "macos")`.
- **K4. Keyboard handling is: `key_context("Graph")` + `.track_focus(&focus_handle)` +
  `.on_action(cx.listener(Self::method))` on one element, and a binding for that context.** The
  binding fires only when focus is inside an element carrying that context (with nothing focused,
  dispatch starts at the root, so only the root's context applies). A context's name is letters,
  digits, `_` and `-` only (a value in `key=value` too): any other character (`Graph.main`) is an error, which `key_context` logs and
  then leaves the element without a context, so its bindings never fire. Proof:
  `probe:src/app.rs#.key_context("Graph")`, `gpuirepo:docs/src/concepts/actions.md#matches only while an element with that context is on the focus path`,
  `gpui:src/keymap/context.rs#fn is_identifier_char`, `gpui:src/elements/interactivity.rs#key_context.try_into().log_err()`.
- **K5. A view that takes keys implements `Focusable` and owns a `FocusHandle` from
  `cx.focus_handle()`.** A mouse press inside a tracked element focuses it, unless a handler that
  runs first (for example on a child) calls `window.prevent_default()` (it is on `Window`;
  the source comment's `cx.prevent_default()` is stale). Proof:
  `probe:src/app.rs#impl Focusable for ProbeView`,
  `gpui:src/elements/interactivity.rs#automatically transfer focus when hitting the element`,
  `gpui:src/window.rs#pub fn prevent_default(&mut self)`.
- **K6. Action handlers are methods `fn select_next(&mut self, _: &SelectNext, window: &mut Window,
  cx: &mut Context<Self>)`** registered through `cx.listener`. Proof: `probe:src/app.rs#fn select_next`,
  `repo:crates/gitmedussa/src/shell/text_input/mod.rs#.on_action(cx.listener(Self::backspace))`.
- **K7. An action handler given to `on_action` is `Fn(&A, &mut Window, &mut App)`:** it gets no view, so
  go through `cx.listener`. A handler written as a closure needs the action's type spelled out
  (`|action: &SelectNext, window, cx|`), because that type is what it is registered under. Changed at the
  2026-12-29 pin: this rule used to warn of a wrong snippet in `docs/key_dispatch.md`; that page is now only a pointer (T3) and
  the guide's examples have the right shape. Proof:
  `gpui:src/elements/interactivity.rs#pub fn on_action<A: Action>(&mut self, listener: impl Fn(&A, &mut Window, &mut App)`,
  `gpuirepo:docs/src/concepts/actions.md#cx.listener`.

## 9. Mouse, drag and drop, menus

- **M1. Right-click is `.on_mouse_down(MouseButton::Right, cx.listener(..))`**; open the menu at
  `ev.position`. Proof: `probe:src/app.rs#MouseButton::Right`, `gpui:src/elements/interactivity.rs#pub fn on_mouse_down(`.
- **M2. A popup menu is `deferred(anchored().position(p).snap_to_window_with_margin(px(8.)).child(panel))
  .with_priority(n)`.** `deferred` paints it after (above) the rest; `anchored` keeps it on screen.
  Give the panel `.occlude()` so clicks do not fall through to rows. Among deferred layers, one
  inside another too, the one painted on top is hit first (nested ones were wrong before the
  2026-12-29 pin). Proof:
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
  `gpui:src/elements/interactivity.rs#pub fn on_mouse_down_out(`,
  `repo:crates/gitmedussa/src/overlay/menu_view.rs#The submenu is`. Tested:
  `repo:crates/gitmedussa/tests/context_submenu.rs#a_click_on_a_submenu_item_chooses_it_and_nothing_else_happens`.
- **M4. Drag and drop is typed:** `.on_drag(payload, |payload, offset, window, cx| cx.new(|_| Ghost{..}))`
  on the source (the closure returns the view drawn under the pointer; `gpui::EmptyView` for none),
  `.drag_over::<Payload>(|style, payload, window, cx| style..)` for the hover look, and
  `.on_drop(cx.listener(|this, payload: &Payload, window, cx| ..))` on the target. One `on_drag` per
  element. A drag starts after the pointer moves more than 2 px. Proof:
  `gpui:src/elements/interactivity.rs#pub fn on_drag<T, W>`, `gpui:src/elements/interactivity.rs#const DRAG_THRESHOLD`,
  `probe:src/app.rs#.drag_over::<RowDrag>`.
- **M5. Dragging a divider is `on_drag(DividerDrag, ..)` on the handle plus `on_drag_move::<DividerDrag>`
  on the parent**, reading `ev.event.position` and `ev.bounds`. Proof: `gpui:src/elements/interactivity.rs#pub fn on_drag_move<T>(`,
  `probe:src/app.rs#on_drag_move(`.
- **M6. Escape during a drag: `cx.stop_active_drag(window)`.** It returns whether a drag was going on.
  Proof: `gpui:src/app/drag.rs#pub fn stop_active_drag`.
- **M7. Files dropped from the OS arrive as the payload type `ExternalPaths`** on the same
  `on_drop::<ExternalPaths>` / `drag_over::<ExternalPaths>` API. Proof: `gpui:src/interactive.rs#pub struct ExternalPaths`.
- **M8. Wheel scrolling is `on_scroll(|&ScrollEvent, window, cx|)`; `on_scroll_wheel` is deprecated.**
  Turn `event.delta` into pixels with `pixel_delta(line_height, viewport_size)`, never by matching on
  `ScrollDelta`: since the 2026-12-29 pin it has a third case, `Pages`, which Windows sends when the
  user has the wheel set to one screen at a time, and which needs the viewport's size. Add up events by
  clamping your position after each (`ScrollDelta::coalesce` is deprecated). Proof:
  `gpui:src/elements/interactivity.rs#renamed to`, `gpui:src/interactive.rs#Pages(Point<f32>)`,
  `windows:src/window/events.rs#ScrollDelta::Pages`.
- **M9. Tooltips are built in: `.tooltip(|window, cx| cx.new(|_| Tip{..}).into())` on an element
  with `.id(..)`** (you supply the view; `hoverable_tooltip` keeps it open while the pointer is on
  it). It shows after 500 ms by default (`tooltip_show_delay(d)` changes it), so a test must
  advance the clock (X6). Not used by the probe. Proof: `gpui:src/elements/interactivity.rs#fn tooltip(mut self, build_tooltip`,
  `gpui:src/elements/interactivity/tooltip.rs#DEFAULT_TOOLTIP_SHOW_DELAY: Duration = Duration::from_millis(500)`.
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
  double-click to reset were not tried. Proof: `gpui:src/elements/interactivity.rs#Useful for implementing draggable`,
  `gpui:src/elements/interactivity.rs#pub fn drag<'b>(&self, cx: &'b App) -> &'b T`,
  `probe:src/app.rs#on_drag_move(`, `probe:tests/interactions.rs#fn dragging_the_divider_resizes_the_graph_column`.

- **M11. An overlay layer (the finder, later the menus) is a sibling of the window's shell, drawn
  `deferred`, with an `occlude`d full-window element; the keyboard goes in on open and back on close.**
  Six facts decide the shape, each read in the source:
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
  `gpui:src/window.rs#let parent_node = self.rendered_frame.dispatch_tree.active_node_id().unwrap();`,
  `gpui:src/window/dispatch.rs#fn dispatch_action_on_node`, `gpuirepo:docs/src/concepts/actions.md#The two phases have opposite defaults`,
  `gpui:src/elements/interactivity.rs#Bind the given callback to an action dispatch during the capture phase.`, `gpui:src/keymap.rs#Precedence is defined by the depth in the tree`,
  `gpui:src/app.rs#pub fn stop_propagation`, `gpui:src/window/focus.rs#pub fn focused(&self, cx: &App) -> Option<FocusHandle>`.
  Tested: `repo:crates/gitmedussa/tests/overlay_layer.rs#with_a_layer_nothing_behind_can_be_clicked_or_scrolled`,
  `repo:crates/gitmedussa/tests/finder_window.rs#the_keys_of_the_window_do_nothing_while_the_finder_is_open`.
- **M12. A list of lines of different heights, with a known height each, is built by hand from a scroll
  container and two spacers; `uniform_list` cannot do it (L2).** Keep the line tops in a vector
  (the finder's `Model`), take the scroll offset from the `ScrollHandle` (clamped, L9), build only the
  lines that meet the view plus an overscan between a spacer as high as what is above and one as high
  as what is below, and scroll to a line with `handle.set_offset(point(px(0.), px(-offset)))`.
  The state is then pure arithmetic and a plain `#[test]`. The wheel works as in any
  `overflow_y_scroll` box (`track_scroll`). Proof: `gpui:src/elements/interactivity.rs#pub fn set_offset(&self, position`,
  `repo:crates/gitmedussa/src/finder/model.rs#pub fn visible_lines`,
  `repo:crates/gitmedussa/tests/finder_view.rs#thousands_of_entries_draw_only_the_rows_in_view`.

## 10. Async work, threads, timers, frames

- **A1. All entity and UI work runs on one foreground thread. Anything that can take more than a
  millisecond (git, file I/O, parsing, sorting) runs elsewhere.** A listener or `render` that blocks
  stops painting and input. Proof: `gpuirepo:docs/src/concepts/async.md#Synchronous computation and blocking I/O still block that thread.`,
  `gpui:src/app.rs#Spawns the future returned by the given function on the main thread`.
- **A2. Foreground async: `cx.spawn(async move |this, cx| { .. })`** (in a view; `this` is a
  `WeakEntity`, `cx` is `&mut AsyncApp`). Await things, then `this.update(cx, |v, cx| { ..; cx.notify() })`
  and stop the loop on `Err`. Proof: `gpui:src/app/context.rs#pub fn spawn<AsyncFn`,
  `probe:src/app.rs#cx.spawn(async move |this, cx|`.
- **A3. Background work: start a thread (or `cx.background_spawn(async move {..})`) and send results
  back through a channel that a foreground task drains.** The probe streams 100,000 rows as batches
  over `futures::channel::mpsc`; it sends counts, not row data, and the view reads rows lazily.
  `background_spawn` exists but the probe did not use it. Details and limits: A10 to A12. Proof: `probe:src/app.rs#futures::channel::mpsc::unbounded`,
  `gpui:src/gpui.rs#fn background_spawn<R>`.
- **A4. A `Task` that is dropped is cancelled.** Keep it in a field or call `.detach()`;
  `Task<Result<..>>` has `detach_and_log_err(cx)`. Proof: `scheduler:src/executor.rs#If you drop a task it will be cancelled`,
  `gpui:src/executor.rs#fn detach_and_log_err(self`.
- **A5. Timers are `cx.background_executor().timer(duration).await`** (never `std::thread::sleep` on
  the foreground, and no timer of another crate: the test scheduler cannot see it). It returns a
  `gpui::Timer`, a future, not a `Task`: to keep one in a field name that type, and drop it to cancel.
  Changed at the 2026-12-29 pin (it was `Task<()>`); a timer of zero length is ready at once. Proof:
  `gpui:src/executor.rs#pub fn timer(&self, duration: Duration) -> Timer`,
  `probe:src/app.rs#.timer(wait)`.
- **A6. `cx.defer(|cx| ..)` runs a closure at the end of the current effect cycle**, when the
  outermost update ends. Use it to run something after the current update finished (E2). A defer
  registered while a frame is drawn (in `render` or paint) runs after GPUI has handed the frame to the
  platform, because the platform's frame callback wraps drawing and presenting in one update. That is
  not always after the frame was presented. Changed at the 2026-12-29 pin: presenting can answer
  `DrawOutcome::Deferred` (macOS, when no drawable is ready yet); GPUI then keeps the scene and presents it
  at a later frame request, so the defer runs first. A measurement of "presented" from a defer can
  therefore be early on macOS. Second exception: the first draw inside the open (S3) presents nothing, so a defer from that draw runs before anything
  was presented; benchmark hooks must be armed after that draw (S9: a defer from the build closure,
  or after the open task). Proof:
  `gpui:src/app.rs#pub fn defer(&mut self`, `gpui:src/window.rs#drawing and presenting frame for window`,
  `gpui:src/platform.rs#GPUI keeps the built scene pending and retries on a later`,
  `gpui:src/window.rs#DrawOutcome::Deferred`, `gpui:src/app.rs#allow a window to draw at least once before returning`.
- **A7. Frame callbacks: `window.on_next_frame(cb)` runs once, at the start of the next frame request,
  before that frame is drawn; `window.request_animation_frame()` asks for one more frame.** Call the
  latter only while something really animates, and check `cx.reduce_motion()` for decorative motion.
  Reason: idle must draw nothing. Proof: `gpui:src/window.rs#pub fn on_next_frame`,
  `gpui:src/window.rs#pub fn request_animation_frame`, `gpui:src/app.rs#pub fn reduce_motion`.
- **A8. GPUI stops drawing while a window is not visible.** macOS: covered, minimised, other Space,
  locked screen. Windows, since the 2026-12-29 pin: hidden, minimised or on another virtual desktop; a
  window that is only covered by others still gets frames there. `on_next_frame` callbacks wait too.
  Anything that waits for a frame (benchmarks, "first rows" timers) needs a
  wall-clock watchdog. A visible window is asked for a frame only while it wants one: on Windows since
  the 2026-12-29 pin (before, at every refresh), on macOS from version 14 on (older ones are asked at every
  refresh). Proof: `macos:src/window.rs#stop_display_link`,
  `windows:src/window.rs#fn is_window_presentable`,
  `windows:src/window/registry.rs#if !requested && was_presentable {`, `apple:src/display_link.rs#so an idle window receives no callbacks.`, `gpui:src/platform.rs#request frames for it until it becomes visible again`,
  `probe:NOTES.md#Rendering stops when the window is not visible`.
- **A9. An unfocused window is capped at about 30 fps** by `WindowOptions::inactive_frame_interval`;
  set it to `None` for benchmark runs. Two more caps hold for a focused window too: about 30 fps in the
  system's Low Power Mode (`low_power_frame_interval`) and about 60 fps when the machine is very hot
  (`thermal_frame_interval`). Benchmark with Low Power Mode off, or the figures are the cap's. Proof:
  `gpui:src/platform.rs#pub inactive_frame_interval`, `gpui:src/platform.rs#pub low_power_frame_interval`,
  `gpui:src/platform.rs#pub thermal_frame_interval`,
  `probe:src/main.rs#inactive_frame_interval = None`.
- **A10. Blocking work never runs on the foreground. A short one-shot job goes to the background
  executor; a long blocking read gets a thread of its own.** `cx.background_executor().spawn(async move { .. })`
  runs a `Send + 'static` future "to completion on a background thread" (macOS: a Grand Central
  Dispatch global queue; Windows: the system thread pool) and returns a `Task<R>` that a foreground
  `cx.spawn` task awaits before it updates the entity (read, never run: the probe used the executor
  only for timers). That pool is for work that ends soon: for blocking I/O the source points to a second
  one, `spawn_blocking` (new at the 2026-12-29 pin; we do not use it, and in a test its closure runs on the
  test's own thread). The long read of a `git` pipe uses what the probe used: a named `std::thread`
  that sends batches over a channel (A3). With `panic = "abort"` a panic on any thread ends the
  app, so that thread returns errors as values and sends them as a message. Proof:
  `gpui:src/executor.rs#Enqueues the given future to be run to completion on a background thread.`,
  `gpui:src/executor.rs#Use this for blocking I/O, not to bound the parallelism of CPU-intensive work.`,
  `apple:src/dispatcher.rs#DispatchQueue::global_queue`, `windows:src/dispatcher.rs#TrySubmitThreadpoolCallback`,
  `probe:src/app.rs#.name("row-stream".into())`, `repo:Cargo.toml#panic = "abort"`.
- **A11. Send batches, not items; the foreground task appends a batch and notifies once.** A channel
  of batches (the probe: `futures::channel::mpsc::unbounded`, `unbounded_send` from the thread, `rx.next().await`
  in a `cx.spawn` task; the product uses the same crate, `futures` 0.3) is the model: the first batch at once so first rows can be drawn, the rest every few milliseconds. An
  unbounded channel has no back pressure, so batch size and interval are the throttle (the probe sent
  1,000 rows every 10 ms during scrolling and kept 94.3 % of frames within 1.5 refresh intervals against 95.5 %
  for plain scrolling; preliminary, loaded machine). `notify` does not draw: it marks the view and the
  window dirty, repeated notifies of one entity inside one effect cycle are deduplicated, and the window
  is drawn when the platform asks for a frame, once per request. Many batches between two frames cost
  as many appends and one draw. Proof: `probe:src/app.rs#futures::channel::mpsc::unbounded::<u32>()`,
  `probe:src/app.rs#while let Some(n) = rx.next().await`, `probe:Cargo.toml#futures = "0.3"`,
  `gpui:src/app.rs#if !self.pending_notifications.insert(*emitter)`,
  `gpui:src/window.rs#let should_draw = invalidator.is_dirty() || force_render;`,
  `probe:NOTES.md#| scroll-stream | 254 |`.
- **A12. Handle the view or the window being gone, and tell the producer to stop.** `WeakEntity::update`
  returns `Err` ("entity released") once the entity is gone, and `update` through a window handle
  returns `Err` ("window not found") for a closed window: leave the drain loop on `Err` (E7) and never
  `unwrap` these. Leaving drops the receiver, so the producer's next send fails and it should stop and
  kill its child process (the probe's thread returns when `unbounded_send` fails); a producer that waits
  long for output also checks a shared cancel flag (our suggestion). While the application quits, the
  window-taking `AsyncApp` methods return `Err`, but its plain ones (`update`, and with it
  `WeakEntity::update` on an entity that still exists) **panic**, as they did before. This can
  only happen in the short wait for the futures given to `on_app_quit`, so such a future must not touch
  the app without `cx.try_update(..)`, which returns an `AppAccessError` instead (new at the 2026-12-29
  pin). Proof:
  `gpui:src/app/entity_map.rs#let entity = self.upgrade().context("entity released")?;`,
  `gpui:src/app.rs#result.context("window not found")`, `gpui:src/app/cell.rs#pub enum AppAccessError`,
  `gpui:src/app/async_context.rs#Panics if the app was released, is waiting for quit futures, or is already borrowed.`,
  `gpui:src/app/async_context.rs#self.try_update(|cx| cx.update_window(window, f))?`,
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
  Clipboard: `cx.read_clipboard(ClipboardKind::Standard)` and
  `cx.write_clipboard(ClipboardKind::Standard, ClipboardItem::new_string(..))`. Changed at the 2026-12-29
  pin: `read_from_clipboard` and `write_to_clipboard` are deprecated. Proof:
  `gpui:src/app.rs#pub fn read_clipboard(`, `gpui:src/app.rs#pub fn write_clipboard(`,
  `repo:crates/gitmedussa/src/shell/text_input/mod.rs#ClipboardItem::new_string`.
- **I4. Tests type with `cx.simulate_input("text")` after clicking the input.** Proof:
  `gpui:src/app/test_context.rs#pub fn simulate_input`, `probe:tests/interactions.rs#simulate_input`.
- **I5. Many inputs in one window share one key context; only the focused one gets a key.**
  Bindings resolve from the focused element upward, so bind once under `"TextInput"` and give
  every input `key_context` + `track_focus`. An action an input does not want (Enter, Up) must
  call `cx.propagate()` or it is swallowed. Focus-in listeners (`cx.on_focus_in`) run only from a
  draw and only for an active window, so do "on focus" work by comparing `is_focused(window)` in
  `render` with the value of the last draw; a test needs a frame after `window.focus` (X6). Proof: `gpui:src/window/focus.rs#self.focus_listeners`,
  `gpui:src/window/focus.rs#pub fn focus(&mut self, handle: &FocusHandle`,
  `repo:crates/gitmedussa/src/shell/text_input/mod.rs#was_focused`.

## 12. macOS and Windows

- **W1. Renderers: Metal on macOS, DirectX 11 on Windows.** The Windows
  exe imports `d3d11`, so a machine needs a Direct3D 11 device at feature level 10.1 or higher
  (`direct:src/directx_devices.rs#D3D_FEATURE_LEVEL_10_1`). `window.gpu_specs()` names the device on both
  systems (macOS since the 2026-12-29 pin). Its doc comment still says it returns `None` on Mac and
  Windows, and so did this rule: the backends' code says otherwise. Proof:
  `direct:src/directx_renderer.rs#pub struct D3D11Renderer`, `direct:src/directx_renderer.rs#pub fn gpu_specs(&self)`,
  `macos:src/window.rs#Some(self.0.lock().renderer.gpu_specs())`.
- **W2. macOS builds without Xcode's `metal` compiler need the `runtime_shaders` feature of
  `gpui_platform`** (shaders then compile at run time; the probe did not measure what that costs). Proof:
  `gpuiplat:Cargo.toml#runtime_shaders`, `probe:NOTES.md#Toolkit`.
- **W3. Windows: link the C runtime statically** (`-C target-feature=+crt-static` in
  `.cargo/config.toml` for both Windows targets). Proof: `repo:.cargo/config.toml#crt-static`.
- **W4. Platform modifier: `cmd` on macOS, `ctrl` on Windows** (K3). Proof:
  `repo:crates/gitmedussa/src/main_window.rs#cmd-r`, `probe:src/text_input.rs#cmd-a`.
- **W5. The dark title bar on Windows is set through `DwmSetWindowAttribute`** after the window opens.
  GPUI sets the same attribute from the system's light or dark setting when it makes the window and again
  each time that setting changes, so ours must be applied again then. Since the 2026-12-29 pin GPUI's own
  call also works on Windows 10 versions 1809 to 1909. Compiled on Windows by CI. Proof:
  `repo:crates/gitmedussa/src/title_bar.rs#DwmSetWindowAttribute(`, `windows:src/util.rs#fn configure_dwm_dark_mode`,
  `windows:src/window.rs#configure_dwm_dark_mode(self.hwnd, appearance`.
- **W6. `window.window_handle()` (GPUI's `AnyWindowHandle`) clashes with
  `raw_window_handle::HasWindowHandle::window_handle`;** call the trait fully qualified. Proof:
  `gpui:src/window.rs#pub fn window_handle(&self) -> AnyWindowHandle`,
  `repo:crates/gitmedussa/src/title_bar.rs#HasWindowHandle::window_handle(window)`.
- **W7. Headless tests run on `TestPlatform` on all three CI targets;** they do not exercise real
  rendering, OS input translation, the OS file drop or the drag preview's looks. Proof:
  `gpui:src/platform/test/platform.rs#pub struct TestPlatform`, `probe:NOTES.md#The test-first behaviour`, "Windows and CI rounds".

## 13. Performance and memory (the project's first priority)

The measurements quoted in F1 to F6 were taken with the probe, on its older GPUI (Zed `7ac54b3`), and were
not repeated at this pin. Use them as a guide to where the cost is, not as today's figures; those are in
`docs/benchmarks/`.

- **F1. Budgets, at 100,000 commits: first rows under 350 ms warm, idle memory under 120 MB, memory growth
  under 10 % after five minutes of scrolling.** (Until 2026-12-10 the first two were 300 ms and 100 MB.) The
  probe, measured by the final harness (run `mac-20261201-2258`), had first rows at a median 215 ms
  (max 235 ms) and idle memory at most 93.9 MB by `footprint`: a bare prototype already took
  more than three quarters of the memory budget, so every cache is a decision. It missed the frame-timing marks. Proof:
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
| return `cx.listener(..)` from a helper closure that takes `cx` | lifetime errors | R3 |
| hold the `impl IntoElement` of a function that took `cx`, then use `cx` | borrow error, from edition 2024 | R9 |
| `flex_shrink()` / assuming Tailwind names | compile error, `flex_shrink(f32)` | R7 |
| `on_scroll_wheel` | deprecated | M8 |
| read `debug_bounds` right after `cx.update(..)` with GPUI's test context | the old layout: nothing redrew | X6, X9 |
| `on_mouse_down_out` alone to close a menu with a submenu | submenu click counts as outside | ignore presses inside the submenu's recorded bounds, or a backdrop (M3) |
| call `window.window_handle()` with `raw_window_handle` imported | ambiguous method | W6 |
| hold `&self.rows` while building elements, or read bench state while mutating it | borrow checker | fill a buffer first, then read it (L4) |
| hover handler written for top-level entries reused on submenu entries | click fell through to the backdrop (found by a test) | separate flag per level; test it |
| wait for a frame in a hidden window | no frames, run never ends | A8 watchdog |
| `debug_bounds` in a release or non-`test-support` build | returns `None` | X4 |

## 15. Testing

- **X1. UI behaviour is tested headless with `#[gpui::test]` and `TestAppContext`: real element
  tree, layout, hit-testing, hover, drag threshold, drop dispatch, key resolution and actions run;
  only the GPU, the OS event translation and real fonts do not.** GPUI's `add_window_view` returns the
  view and a `gpui::VisualTestContext` by value (`let (view, mut cx) = ..`; before the 2026-12-29 pin a
  `&mut`); the product's tests use their own context instead (X9). Seeds, iterations and parking
  failures: the `gpui-test` skill (read its `PINNED-VERSION-NOTES.md` too). Proof:
  `gpui:src/app/test_context.rs#-> (Entity<V>, VisualTestContext)`,
  `probe:tests/drag_drop.rs#gpui::test`.
- **X2. Test-first means a stub that compiles and a test that fails for the right reason, committed
  red, then the implementation with the test unchanged.** The probe's drag test did exactly that
  (`probe:NOTES.md#The test-first behaviour`). The pattern, with code, is in
  [reference/testing-pattern.md](reference/testing-pattern.md).
- **X3. Give views small read accessors for tests** (`selected()`, `drop_menu_rows()`,
  `context_menu_open()`), and tag elements with `.debug_selector(|| "row-2".into())` so the test
  clicks where the element really is (`cx.debug_bounds("row-2")`). Proof:
  `gpui:src/elements/interactivity.rs#fn debug_selector`, `probe:tests/interactions.rs#debug_bounds`.
- **X4. Selectors are recorded only in debug builds with the `test-support` feature** (otherwise
  `debug_bounds` returns `None`). Run UI tests with plain `cargo test`, never `--release`. Proof:
  `gpui:src/elements/interactivity.rs#Selectors are only recorded in debug builds`.
- **X5. Drive input with `simulate_mouse_down/move/up`, `simulate_click`, `simulate_keystrokes("down
  escape")`, `simulate_input("abc")`, `simulate_event(FileDropEvent::..)`.** A drag needs a press, a
  move of more than 2 px, a move to the target, a release. Hover needs a `simulate_mouse_move`.
  `simulate_keystrokes` parses for the host OS, so `secondary-` works there, and it runs the
  executor until parked. Changed at the 2026-12-29 pin: each keystroke is a press **and** a release, so
  `simulate_keystrokes("enter")` or `"space"` clicks a focused element that has an `on_click`; to hold a
  key, send a `KeyDownEvent` with `simulate_event`. Each press and each release first draws a dirty
  window, so what a key changed is drawn before its release. The first mouse move makes the window hovered, and
  redraws all of it, cached views included: a test that counts draws moves the mouse in before it
  starts to count, and leaves with a `MouseExitEvent`. Mouse events first deliver a frame the window
  asked for, then hit-test. Proof: `gpui:src/app/test_context.rs#pub fn simulate_keystrokes`,
  `gpui:src/app/test_context.rs#The first mouse move hovers the window until it receives a`,
  `gpui:src/app/test_context.rs#Deliver a pending frame before platform input so hit testing uses the`,
  `gpui:src/elements/interactivity.rs#// Press enter, space to trigger click, when the element is focused.`,
  `probe:tests/drag_drop.rs#simulate_mouse_move`.
- **X6. A test delivers frames, tasks and time itself.** Changed at the 2026-12-29 pin: a test window
  no longer redraws after an update. With GPUI's own context: `run_until_parked()` runs the ready tasks and
  draws nothing; `run_frame()` delivers one display tick to every window that asked for one
  (`on_next_frame` callbacks, draw, present) and runs no task; `run_until_parked_with_frame()` is tasks, one
  frame, tasks; `advance_clock(d)` moves the fake clock and runs tasks as their timers expire. They are
  methods of the context; the same names on `cx.executor()` are deprecated. So
  `cx.update(..)` then `debug_bounds(..)` gives the old layout until a frame came. Opening a window
  still draws it once; `add_window_view` no longer runs tasks. The product's own context draws dirty
  windows by itself (X9). A window from `cx.open_window(..)` exists
  only once its task has run: await it, run the scheduler, or use the product's `open_now` test helper,
  which runs that one task and asserts nothing else ran first (`reference/testing-pattern.md`).
  `cx.quit()` only asks: the quit handlers run at the next `run_until_parked()`, and `#[gpui::test]`
  does both at the end of each test. Then the quit handlers really run and the windows are gone. Closing
  the last window does not quit a test application, on any system: it starts with `QuitMode::Explicit`.
  Proof: `gpui:src/app/test_context.rs#Drain ready tasks without delivering display ticks or advancing time.`,
  `gpui:src/app/test_context.rs#pub fn run_frame(&self) -> bool`, `gpui:src/app/test_context.rs#pub fn run_until_parked_with_frame(&self)`,
  `gpui:src/app/test_context.rs#Advance virtual time and run tasks as timers expire.`, `gpui:src/app/test_context.rs#pub fn quit(&self)`,
  `gpui:src/app/test_context.rs#.with_quit_mode(crate::QuitMode::Explicit)`.
- **X7. Pure logic (graph layout, parsing, git output) is tested without GPUI at all;** only code that
  needs elements, focus or input goes through `TestAppContext`. Keep views thin so most code is the first kind. Proof: the probe's data layer is its own crate,
  `probe:Cargo.toml#probe-core`.
- **X8. Scale factor, painted quads and the folder picker are testable; paths and the look on a
  screen are not.** The test window starts at scale 2.0 and `cx.simulate_scale_factor_change(1.5)` (on
  `VisualTestContext`) changes it and keeps the logical bounds, so test the pure geometry (P10) at 1,
  1.25, 1.5, 1.75 and 2. With the `test-support` feature, `window.painted_quads()` returns the quads of
  the last drawn frame, bounds in device pixels after snapping (P9) and not yet clipped, so a test can
  check lane and row quads at fractional scales; a quad wholly outside its content mask, or without any
  visible colour, is not in the list. One `paint_quad` with a border or rounded corners is stored as
  several quads (the inside and the strips around it), so look for a quad, do not count them.
  `window.painted_underlines()` is the same for underlines. Deliver a frame before reading them (X6). Paths cannot be read back with `test-support` alone (the scene accessor needs
  `bench-support`), and `window.render_to_image()` needs a headless renderer the test platform does not set up by default. What a curve looks like is looked
  at by a person. The picker is O2. Proof: `gpui:src/platform/test/window.rs#scale_factor: 2.0,`,
  `gpui:src/app/test_context.rs#pub fn simulate_scale_factor_change`, `gpui:src/window.rs#pub fn painted_quads(&self) -> Vec<Quad>`,
  `gpui:src/window.rs#whose bounds don't intersect their content mask are culled at paint time`,
  `gpui:src/window.rs#Splitting off the interior leaves only the strips around it`,
  `gpui:src/window.rs#pub fn rendered_scene(&self) -> &Scene`,
  `gpui:src/platform/test/window.rs#render_to_image not available: no HeadlessRenderer configured`.
- **X9. The product's window tests use `crate::visual::VisualTestContext`
  (`crates/gitmedussa/tests/common/visual.rs`), not GPUI's.** It wraps GPUI's context and adds one rule:
  after each of its calls, windows left dirty are drawn, as GPUI's test windows did before the
  2026-12-29 pin. Open with `cx.add_visual_window(..)`, or `VisualTestContext::from_window(..).into_mut()`
  after `open_now`; on a plain `TestAppContext` call `cx.run_drawn()` instead of `run_until_parked()`. Its
  limits: (1) it draws at once, where the application waits for a display tick and may skip some, and it
  does not present; `on_next_frame` callbacks wait for `cx.run_frame()` or for the frame that
  `simulate_event` and the mouse calls deliver first, so a test about when a frame comes uses GPUI's context (X6); (2) only
  the methods it defines draw, a method reached through its `Deref` to GPUI's context does not;
  `run_until_parked()` draws after each task, but tasks that a `simulate_*` call sets going count as one
  draw; (3) `into_mut` leaks the context on purpose, so GPUI's check for leaked entities
  (`GPUI_LEAK_DETECTION`) does not run; (4) it finds dirty windows in
  `App::debug_state()`, whose shape GPUI does not promise, and panics when that changes; (5) that look
  allocates: tests that count allocations leave it out with `checking_for_dirty_windows()`. New at the
  2026-12-29 pin. Recheck `crates/gitmedussa/tests/common/visual.rs` whenever the GPUI pin moves (the maintainer
  accepted limits 3 and 4 on that condition, 2027-01-01). Proof: `repo:crates/gitmedussa/tests/common/visual.rs#pub struct VisualTestContext(gpui::VisualTestContext);`,
  `repo:crates/gitmedussa/tests/common/visual.rs#fn draw_dirty_windows`, `repo:crates/gitmedussa/tests/common/visual.rs#fn add_visual_window`,
  `repo:crates/gitmedussa/tests/common/visual.rs#fn run_drawn`.

## 16. Operating-system dialogs and menus

- **O1. The folder picker is `cx.prompt_for_paths(PathPromptOptions { files: false, directories: true,
  multiple: false, starting_directory: None, prompt: None })`, which returns at once with a oneshot
  receiver.** `starting_directory` is new at the 2026-12-29 pin; `None` keeps the system's choice.
  Await the receiver in a `cx.spawn` task. The value is
  `Result<Result<Option<Vec<PathBuf>>>, Canceled>`: the outer error is a dropped sender, the inner error
  a platform failure, `None` the user cancelling, `Some(paths)` the choice. Handle all four and never `unwrap`. macOS shows an `NSOpenPanel` with `canChooseDirectories`;
  Windows an `IFileOpenDialog` with `FOS_PICKFOLDERS` when `directories` is set, and it cannot mix files
  and folders. The result is a folder, not yet a repository: ask the Git layer. On Windows the dialog
  is owned by the active window and runs on a thread of its own. On macOS the panel is started with
  `beginWithCompletionHandler`, neither as a sheet nor with `runModal`; not verified: whether the window
  can be used while it is open. Read, never run by a test. Proof: `gpui:src/app.rs#pub fn prompt_for_paths(`,
  `gpui:src/platform.rs#pub struct PathPromptOptions`, `gpui:src/platform.rs#pub starting_directory: Option<PathBuf>`,
  `macos:src/platform.rs#panel.setCanChooseDirectories(options.directories);`, `macos:src/platform.rs#panel.beginWithCompletionHandler(&handler);`,
  `windows:src/dialog.rs#dialog_options |= FOS_PICKFOLDERS;`, `windows:src/dialog.rs#folder_dialog.Show(Some(window))`.
- **O2. Test the picker without a dialog, on the test platform: `cx.platform()`.** After the code asked
  (if it asks inside a task, call `cx.run_until_parked()` first), `cx.platform().did_prompt_for_paths()`
  is true; `cx.platform().simulate_path_prompt_response(|options| Some(vec![path]))` answers it (`None`
  is cancel; more than one path for a non-multiple prompt panics), then `cx.run_until_parked()` lets the
  awaiting task run (X6). Changed at the 2026-12-29 pin: these were methods of the context. The
  clipboard moved the same way: with `gpui::Platform as _` in scope,
  `cx.platform().read_clipboard(ClipboardKind::Standard)`. Proof:
  `gpui:src/platform/test/platform/simulation.rs#pub fn simulate_path_prompt_response`,
  `gpui:src/platform/test/platform/simulation.rs#pub fn did_prompt_for_paths`,
  `gpui:src/app/test_context.rs#pub fn platform(&self) -> &TestPlatform`.
- **O3. macOS menu bar: `cx.set_menus([Menu::new("gitMedussa").items([MenuItem::action("Open...", Open), ..])])`.**
  Each `Menu` is a top-level menu; items are `MenuItem::action`, `separator()`, `submenu(..)`,
  `os_action(.., OsAction::Copy)`; `.checked(b)` and `.disabled(b)` are plain flags, so call `set_menus`
  again when they change (the example does). A menu named "Window" becomes the system window menu. A
  chosen item runs `cx.dispatch_action`: through the active window's focus tree, or, with no active
  window, straight to the global handlers registered with `cx.on_action(|a: &A, cx| ..)` (the
  example's Quit; they run at the end of the bubble phase). Bind keys before
  `set_menus`, which passes the keymap to the backend; the shortcut shown is that of the
  highest-priority binding active where the focus is (none is shown for a sequence
  of keys), and an item is greyed out when nothing can receive its action. Read, never run here. Proof:
  `gpui:src/app.rs#pub fn set_menus(`, `macos:src/platform.rs#fn create_menu_bar`, `macos:src/platform.rs#if menu_config.name == "Window"`,
  `gpui:src/platform/app_menu.rs#cx.dispatch_action(action)`, `gpui:src/platform/app_menu.rs#binding: window.highest_precedence_binding_for_action(action)`, `gpui:examples/set_menus.rs#set_app_menus(cx);`.
- **O4. On Windows `set_menus` draws no menu bar.** GPUI keeps the list and returns it from
  `cx.get_menus()` (`None` until the first `set_menus`); the Windows backend does not implement
  `install_menus`, whose default does nothing, and the menu-action callback is called only for jump-list
  (dock) entries. A menu bar on Windows is ours to draw with elements, from the same action list, so
  keep the menu data in one place both use. Changed at the 2026-12-29 pin: the list is made of `Menu`
  and `MenuItem`; `OwnedMenu` and `OwnedMenuItem` are deprecated names for them. Nothing here was run on
  Windows. Proof: `gpui:src/platform.rs#fn install_menus(&self, _menus: &[Menu], _keymap: &Keymap) {}`,
  `windows:src/platform.rs#fn handle_dock_action_event`, `gpui:src/app.rs#pub fn get_menus(&self) -> Option<Vec<Menu>>`,
  `gpui:src/platform/app_menu.rs#pub type OwnedMenuItem = MenuItem;`.
