# How the rules were checked, what was dropped, what is unproven

Checked on 2026-12-03 against Zed commit `7ac54b354902618be46dccf90c06edffdf0b87dd`, read from
cargo's git checkout. Re-checked on 2026-12-10 against `0b8d056a5f11bb26f25ab3370523102612b20d84`,
the pin until 2026-12-29 (see "Pin move to 0b8d056"). Re-checked on 2026-12-30 against GPUI commit
`8033604e6b36262fd4548998ff5d0091d824ff37` of its own repository, the pin since then (see "Pin move to
8033604" at the end; the sections before it describe the older pins and are kept as history). Re-run `python3 -I .claude/skills/gpui-rules/check-citations.py` whenever the
pin or a rule changes.

## Method

1. Every rule was written while the source file (or the probe file, or both) was open; none from
   memory. The community checklists named in the brief were not used as a source of claims.
2. Every rule carries one or more citations `<prefix>:<path>#<symbol>`. `check-citations.py` fails
   if the file is missing or the literal symbol is not in it. That proves the *place*, not the
   *claim*: the claim was read by me. Anything the machine check cannot show is marked below.
3. Where a rule rests on the probe's measurements (`NOTES.md`), it says so. The numbers were taken
   under load on one machine (the notes say so) and are indicative.
4. Nothing was built or run for this skill. The probe's own tests and CI runs are the only runtime
   evidence (the probe's tests passed on macOS and both Windows targets).

## Evidence per rule

Classes (a rule can have several):

- **A**: read in the pinned GPUI source (code or its doc comment); the citation points at it.
- **B**: shown by the probe's code or tests, which compile and pass on the probe's own, older pin
  (Zed `7ac54b3`; macOS, and Windows x64 and ARM64 on CI). At today's pin they are not compiled: what
  holds the rule up today is A beside it, or P.
- **P**: shown by the product's code or tests at today's pin (the branch that moved the product; its
  tests were not run again for this skill).
- **C**: rests on the probe's notes or the probe-results document (measured or reported there), not
  re-derived here. The figures are from one machine under some load.
- **D**: guidance for this project, not a statement about GPUI.
- **E**: read in the source but never run by anyone (no probe code, no test uses it).

`check-citations.py` fails if a rule in `SKILL.md` has no row in this table.

| Rule | Classes |
|---|---|
| T1 | A |
| T2 | A, D |
| T3 | A |
| T4 | A |
| T5 | D, P |
| T6 | C, D |
| S1 | A, B |
| S2 | A, B |
| S3 | A |
| S4 | A, B |
| S5 | A, P |
| S6 | B, P |
| S7 | A, B, E |
| S8 | A, C, E |
| S9 | A, D, P |
| E1 | A |
| E2 | A |
| E3 | A |
| E4 | A, B |
| E5 | A, B |
| E6 | A, B |
| E7 | A, B |
| E8 | A, E |
| R1 | A |
| R2 | A |
| R3 | A, C, P |
| R4 | A, B |
| R5 | A, C |
| R6 | A, B |
| R7 | A, C |
| R8 | A, B |
| R9 | A, P |
| L1 | A, B |
| L2 | A, E |
| L3 | A, B |
| L4 | B, D |
| L5 | A, B |
| L6 | A, B |
| L7 | A, P |
| L8 | A |
| L9 | A, P |
| L10 | A, P |
| L11 | A, P |
| L12 | A, D, E |
| L13 | A, E |
| P1 | A, B |
| P2 | A, B |
| P3 | A, B |
| P4 | A, B |
| P5 | A |
| P6 | A, B |
| P7 | A |
| P8 | C |
| P9 | A, E |
| P10 | A, C, D, E |
| P11 | A, E |
| P12 | A, E |
| Y1 | B |
| Y2 | A, B |
| Y3 | A, B |
| Y4 | A, B |
| K1 | A, B |
| K2 | A, C |
| K3 | A, B, E |
| K4 | A, B |
| K5 | A, B |
| K6 | B, P |
| K7 | A |
| M1 | A, B |
| M2 | A, B |
| M3 | A, B, C, P |
| M4 | A, B |
| M5 | A, B |
| M6 | A, B |
| M7 | A, B |
| M8 | A |
| M9 | A, E |
| M10 | A, B |
| M11 | A, P |
| M12 | A, P |
| A1 | A |
| A2 | A, B |
| A3 | A, B, E |
| A4 | A |
| A5 | A, B |
| A6 | A |
| A7 | A |
| A8 | A, C |
| A9 | A, B |
| A10 | A, B, E |
| A11 | A, B, C, D |
| A12 | A, B, D, E |
| I1 | A, B |
| I2 | A, B |
| I3 | A, P |
| I4 | A, B |
| I5 | A, P |
| W1 | A, C |
| W2 | A, C |
| W3 | P |
| W4 | B, P |
| W5 | A, P |
| W6 | A, B, P |
| W7 | A, C |
| F1 | C |
| F2 | C, D |
| F3 | C, D |
| F4 | C |
| F5 | C, D |
| F6 | C, D |
| X1 | A, B, P |
| X2 | B, D |
| X3 | A, B |
| X4 | A |
| X5 | A, B |
| X6 | A, D, P |
| X7 | D |
| X8 | A |
| X9 | P, D |
| O1 | A, E |
| O2 | A |
| O3 | A, E |
| O4 | A, E |

## Corrections to the probe's notes, found by reading the source

1. **`secondary-` is not "absent".** `NOTES` round 3 says this version's parser has no platform-neutral
   modifier. The source has it, but only for dynamic bindings: `KeyBinding::new` takes a
   `&'static str` and parses with `Keystroke::parse`, which rejects `secondary-` (the probe's panic);
   `KeyBinding::load(.., cx)` and `Keystroke::parse_with_os` accept it, and the test harness's
   `simulate_keystrokes` uses `parse_with_os`. (`gpui:src/platform/keystroke.rs#eq_ignore_ascii_case("secondary")`)
2. **`debug_selector` needs `test-support` as well as debug assertions.** `NOTES` says only debug
   assertions. The source records selectors under `cfg(any(test, all(debug_assertions, feature =
   "test-support")))`. (`gpui:src/elements/interactivity.rs#Selectors are only recorded in debug builds`)
3. **`docs/key_dispatch.md` was out of date** for `on_action` (closure takes the view); the method
   signature is `Fn(&A, &mut Window, &mut App)`. (`gpui:src/elements/interactivity.rs#pub fn on_action<A: Action>`)
   The page is gone at the 2026-12-29 pin.
4. The probe's belief that `cx.defer` callbacks run after `present()` is **confirmed for frames drawn by
   the platform's frame callback**, which wraps `draw()` and `present()` in one update whose end runs
   the deferred effects (since the 2026-12-29 pin presenting may be put off to a later frame on macOS,
   so a defer can run first: A6). It does **not** hold for the first draw inside `open_window`, which has no
   `present()` (A6). The probe arms its first-rows hook after `open_window`, so its figures are not
   affected. (Reviewer's correction: the first version of this log called the belief unconfirmed.)
5. **`prevent_default` is on `Window`**, not on `cx` as a comment in the source says (K5).

## Rules I considered and dropped (could not verify, or not for this product)

- "GPUI re-renders only the notified view": false for uncached views (they render on every draw, see R1);
  true only for `Entity::cached` (E8). Written as R1 and E8 instead.
- "Use `cx.observe_global` / `Global` for app-wide state": exists in the source but nothing in the
  probe or the product plan uses it, and I did not read its semantics through. Dropped.
- "Use GPUI's `gpui_tokio` for async I/O": the crate exists; not read, not part of the plan (Git
  work is a long-lived `git` process). Dropped.
- "Animations with `with_animation`": in `gpui:src/elements/animation.rs`, not read through; the
  product's idle rule (F2) argues for few animations. Dropped.
- "Application menus (`cx.set_menus`) and the macOS menu bar": dropped on 2026-12-03 because nothing in
  the probe used them; read through and written as O3 and O4 on 2026-12-04.
- "Scrollbars and popup menus have ready-made GPUI parts": false at the pin (they live in Zed's
  `ui` crate); recorded as L7 and T6 instead. Tooltips are different: `gpui` has the mechanism
  (`.tooltip(..)`, show delay, hover), you supply the view; recorded as M9. (Reviewer's correction:
  the first version listed tooltips as absent.)
- Rules about `gpui-component`, `AprilNEA/gpui-skills` and `longbridge/gpui-component` skills: out
  of scope by the brief. Not read for claims.
- "Windows: how title bar, resize and caption buttons behave when drawn by the app": probe did not
  attempt it. Dropped.
- "Memory and CPU cost of `deferred`, `anchored`, `occlude`": not measured. Dropped.
- Per-frame cost numbers other than the probe's own. Dropped.

## Added on 2026-12-04 (iteration 1, package 3)

Rules S7, S8, L8 to L13, P9 to P12, M10, A10 to A12, X8 and O1 to O4, written while the pinned source
was open, with `check-citations.py` run afterwards. The same method as above, with these differences:

- **No build, no run.** Nothing was compiled or run for these rules, and the probe has no code for
  most of the topics. They are mostly classes A and E: read in the source, never run by anyone. Where a
  rule says "not run", "read, not run" or "our plan", that is the limit of what was shown.
- **P10 contains a computation.** The widths quoted there come from reproducing `round_half_toward_zero`,
  `round_to_device_pixel` and `snap_bounds` in a short script in f32 (one pixel and two pixel quads at
  every quarter pixel position from 0 to 100, scales 1, 1.25, 1.5, 1.75 and 2), and from checking that
  `n / s` positions give a width of exactly `m` for scales 1 to 3 over 5,000 device pixels. The script
  is not kept in the repository. No fractional-scale screen was looked at.
- **Zed's `ui` scrollbar is evidence for L9 to L11 as reading only.** It compiles against this pin
  (it is in the same checkout) but the product does not use it (T6).
- **Not verified, left out of the rules**:
  - Whether the executors of `Application` can run work before `Application::run` (S7 says to use a
    thread instead).
  - How long a job may block the background executor's threads (GCD queue, Windows pool; A10). At 8033604
    the source answers it: blocking I/O belongs on `spawn_blocking`.
  - Where the Windows and macOS folder dialogs open, and whether they block the window (O1).
  - How the macOS menu shows shortcuts and greys out items (O3), and anything about a menu on Windows
    beyond "the backend draws none" (O4).
  - That OS delivery of `mouseDragged:` continues outside the window on macOS (L11).
  - That a canvas after a list sees this frame's scroll values in its prepaint (L9, tree order only).
  - Whether the one-device-pixel overdraw guard in P10 is needed; it is cheap insurance, not a finding.
  - **Still missing, left for a later iteration:** the caret that stops blinking when idle.
- **T6 was reworded** because the decision it pointed at is now recorded in
  `docs/architecture/decisions.md`; the old citation had also stopped resolving.

## Review of the 2026-12-04 rules (iteration 1, package 3)

An independent reviewer re-read all 21 new rules against the pinned source and the probe, and
recomputed P10 in f32 from `round_half_toward_zero` (edges at `n / s` plus a canvas origin at `N / s`,
scales 1 to 3: no failure; logical 1 px and 2 px widths as P10 states, and 2.25 varies too). Changes:

- **X8 was wrong.** It said no test API reads back painted quads. `window.painted_quads()` and
  `painted_underlines()` exist under `test-support` and Zed's own tests use them. Rewritten; P9 and
  P10 point to it. Paths still cannot be read back with `test-support` alone.
- **L9 and L13 were misleading.** In `render`, `offset()` is not just last frame's: the wheel handler
  adds its delta unclamped and notifies, and the clamp comes in the next prepaint. The rules now say to
  clamp what is read to `-max_offset()..0`, as Zed's scrollbar does.
- **L11 overstated `capture_pointer`.** It only makes `is_hovered` true for one hitbox until the next
  mouse up; it routes nothing.
- **L10** gained the zero guards (no thumb when `max_offset` is zero or the thumb does not fit).
- **L12** takes time from `cx.background_executor().now()` so the fake clock works in tests.
- **P10** said only scales 1 and 2 give a constant width; it is every whole-number scale.
- **S8** says "first draw" rather than "first frame": the draw inside `open_window` is not a present.
- **O2** notes `run_until_parked()` before `did_prompt_for_paths()` when the code asks inside a task.
- "Read, never run" was added to the text of P11, P12, O1, O3 and the executor half of A10 (class E
  added to A10).

## Pin move to 0b8d056 (2026-12-10, fix round after iteration 3)

The pin moved from `7ac54b3` (2026-11-30) to `0b8d056` (2026-12-05), 110 commits, the smallest
move that contains Zed #67878 (macOS: rebuild a view's display link when its window becomes visible,
so a window keeps drawing after an external display sleeps and wakes). Every commit with that fix
also contains #66285, which made `App::open_window` return a `Task`.

- `check-citations.py` found all 274 citations at the new pin before any rule was edited: no
  citation moved out of its file.
- **Rewritten for the asynchronous open:** S3 (the open is a task), S8 (the build closure and first
  draw run in the open's task), A6 (when benchmark hooks may be armed), F4 (nothing between the open
  and the wiring), X6 (how a test waits for the open). **New:** S9 (wire the handle with a defer from
  the build closure, not after awaiting the task): class A for the GPUI part, D for the choice. The
  probe never ran it; the product's tests (`crates/gitmedussa/tests/window_opened.rs`) run it on the
  test platform, and nobody has timed it on a screen. T1 and T2 name the new pin; T1's proof is now
  the product's manifest, because the probe keeps the old pin.
- Read again for this move and unchanged in substance: the test platform's `add_window*` (now
  `open_window_sync`), `run_until_parked` and `tick` in the scheduler, `QuitMode::LastWindowClosed`
  (checked only when a window closes, so no window during start-up does not quit).
- The copied `gpui-test` skill is byte-identical at both commits; its notes were re-read against the
  new source (see `../gpui-test/PINNED-VERSION-NOTES.md`).
- Other GPUI changes in the 110 commits, read in their commit messages and, where they touch a
  rule's ground, in the diff: glyphs placed from an anchor on long lines (#67667, P7 unchanged),
  tooltips dropped by a scroll before they show and following a moved element (#66681, M9
  unchanged), app-level action handlers counted by `is_action_available` (#67831), a self-balancing
  hit-test tree (#67446, same hit-test rules as P11), colour glyphs found from font tables (#67539),
  reversed right-to-left text fixed on Windows (#67281), Windows window teardown order (#67847),
  sized CoreText fonts cached per font and size (#67600), `taffy` 0.15 to 0.16 (`gpui:src/taffy.rs`
  itself unchanged). None needed a rule change here. The product compiled with no change beyond the
  asynchronous open, and its tests pass on macOS.
- **GPU sprite atlases rewritten (#67659, `bedb37f6da`).** The Metal, wgpu and DirectX atlases
  changed together: packed pages use the `etagere` allocator (already in the lock file before the
  move), tiles over 512 px in either side get a texture of their own at exact size, image pages are
  kept apart from glyph and SVG pages, Metal frees packed tiles only after the frames that used them
  are done and counts a texture by its allocated size, inactive image tiles are evicted past 64 MiB,
  glyphs and SVGs are purged when the scale factor changes, and DirectX samples with `CLAMP` instead
  of `WRAP` and clears its shader slot after drawing. What it may change here: idle memory (atlas
  pages are sized and kept differently; the benchmark's idle figure is the check) and how glyphs
  and icons look on Windows at their edges (`CLAMP`; to be looked at by eye). Nothing here was
  measured or seen.
- Lower risk, read in the commit messages:
  - #67843: the variable-height `list` uses its sum tree less; same public API. The product's long
    lists are `uniform_list`, which it does not touch.
  - #67831: `Window::is_action_available` now also counts app-level handlers (`cx.on_action`), and
    `App::is_action_available` leaves that to the window when one is active. Where it may show:
    whether a macOS menu item for an app-level action (the product's Quit) is enabled.
  - #66556: macOS system window tabs re-read their group when a window becomes active. The product
    does not turn system window tabs on.
  - #66680: Windows 11 pop-up windows (`WindowKind::PopUp`) lose the system border. The product
    opens no pop-up window.
  - #67738: Windows toast notifications are posted outside the caller's update. The product shows
    no system notifications.
  - #67753: the test platform records `open_with_system` and accepts URL scheme registration
    instead of panicking. Tests only.
  - #67671: `App::set_restart_arguments`, new and unused here.
  - #67686: mouse presses over native views follow the usual hitbox rules. The product has no
    native views.

## Pin move to 8033604 (2026-12-30, round 0.6.2)

The pin moved from Zed `0b8d056` (2026-12-05) to `8033604` (2026-12-29) of GPUI's own repository. Files
moved between crates and modules, so every rule and citation was looked up again by hand in both
checkouts; the release notes in the new repository were used as a list of places to look, not as proof.
Nothing was built or run for this.

- **Before any edit**, the 308 citations at the old pin all resolved there; with only the crate folders
  renamed, 66 failed at the new pin. Most had moved: `elements/div.rs` to `elements/interactivity.rs`,
  `window.rs` to `window/focus.rs` and `window/dispatch.rs`, `path_builder.rs` to `path.rs`.
- **Rewritten because GPUI now does something else:** T1 to T4 (repository, checkout, guide, no patches),
  S5 (window bounds are the frame), L9 (the wheel clamps, and is silent at an end stop), L10
  (`pixel_delta` takes the viewport), L13 (why the header still clamps), K7 (the wrong page is gone), M8
  (`Pages`), A5 (`Timer`), A6 (`DrawOutcome::Deferred`), A8 (Windows stops hidden windows too), A12 (a
  panic while quitting), I3 (clipboard calls), X1, X5, X6 (tests deliver their frames; keys are released;
  the pointer enters the window), O1, O2, O4.
- **A sentence added for a change in GPUI:** K2 (a dash after the key), K4 (characters in a context), M2
  (hit order of nested deferred layers), P9 (corner radii), P11 (a listener lives as long as what painted
  it is reused), P12 (no hover outside the window), Y4 (a key press takes the whole hover style), W5
  (Windows 10), A10 (`spawn_blocking`), T6 (Zed's crates are elsewhere).
- **Corrected or completed without a change in GPUI:** E8 (what redraws a cached view), A7 (the callbacks
  run before the next draw, not "after the current frame"), W1 (it said GPUI cannot name the graphics
  device, from a doc comment that the backends' code contradicts; on Windows this was wrong at the old
  pins too), A11 (the product does use `futures`), O3 (how shortcuts and grey items are decided), X8
  (quads outside the mask are not in the list), M6 (the return value). Small wording only: T5, S3, S9, I5.
- **Proof replaced:** L7, L9, L10 and L11 leaned on the scrollbar of Zed's `ui` crate, which is not in the
  new repository. The product's own scrollbar, written from those rules and tested, is the proof now.
- **New:** X9, the window context the product's tests use.
- **Rules whose only proof was the probe** (M5, I4, K6, R8, S6, W3, W4, W6, W7) have a second proof at
  this pin. P8, F1 to F6, X2 and X7 are measurements or guidance, not statements about GPUI's source;
  the measurements were made on the older pins and were not repeated here.
- **Still not verified**, as before: that macOS keeps delivering `mouseDragged:` outside the window (L11),
  whether the folder dialog blocks the window on macOS (O1), the look of anything at a fractional scale
  (P9, P10), anything about menus run on Windows (O4).
- **For the reader of old notes and tests.** `gpui:src/app/test_app.rs` and its `TestApp` are gone; so are
  `TestAppContext::skip_drawing` and `on_quit`. `run_until_parked`, `tick` and `advance_clock` on an
  executor are deprecated in favour of the context's.
- **After the edits** `check-citations.py` checked 366 citations, none failing (the review below added
  some). On a tree without the product's move to this pin the `repo:` citations of code that only the move
  has fail (T1, S5, X9 and the testing pattern).
- The copied `gpui-test` skill was copied again; see `../gpui-test/PINNED-VERSION-NOTES.md`.

### Review of this recheck (2026-12-30)

A second reader opened the source at `8033604` (and at `0b8d056` where a rule says "changed") for every
rewritten rule, for X9, and for a sample of the others: S2, E2, E5, E7, R2, R4, R6, R7, L1, L2, L5, L6, L8,
P3, P4, P7, K1, K5, M3, M4, M9, M11, A1, A2, A4, A9, I2, W6, X3, X4. Nothing was built or run. Corrected:

- **F1** (kept as "unchanged") gave the budgets of before 2026-12-10, 300 ms and 100 MB. They are 350 ms
  and 120 MB, and the growth gate was missing. S3 repeated the old figure. F2 to F6 were read again for the
  same fault: none. That the probe's figures are old is now said in the text (section 13, P8).
- **S5** the Windows border is one device pixel only at 100 %; and the "changed" sentence was unclear:
  before, the open took the bounds as the content on both systems.
- **A8** macOS asks for frames on demand only from version 14; older ones use another display link.
- **A12** the panic while quitting is not new: at the old pin the app was borrowed during that wait, so the
  same call panicked too. New are `AppAccessError` and `try_update`.
- **L11** the scrollbar stops the press and the release, not the moves.
- **X8** `painted_quads()` splits a bordered or rounded quad into several (true at the old pin too).
- **X5** and the table in `testing-pattern.md`: a key's release draws what its press changed;
  `dispatch_action` differs from the keys and has a row of its own.
- **Completed:** E8 (opacity, a view inside, mouse to keyboard), A9 (two more frame-rate caps), Y4 (what
  brings hover back), P9 (which radii are cut), O1 (how macOS starts the panel), O3 (sequences of keys).
- **Wording:** T4 (the `calloop` fork is gone, not just unneeded), K7 (the old page is a pointer, as T3 says).
- **Citations** of E8, M11, P12 and X5 used a string whose first hit is another place; they now name the right one.

## Move to Rust edition 2024 (2027-01-01)

Same pin. R3 said that a helper closure around `cx.listener(..)` fails "on edition 2021"; R9 is new.
Both were compiled in a scratch copy of the product at this pin, on 2021 and on 2024 (the scratch code is
not kept):

- **R3.** A closure that takes `cx: &mut Context<V>` and returns the listener fails on both editions; one
  that uses the surrounding `cx` compiles on both.
- **R9.** Two calls of a function `(cx) -> impl IntoElement` whose results are both held compile on 2021
  and fail on 2024. Without its `+ use<>`, each of `ContextMenu::submenu` and the `button` of
  `text_input/steppers.rs` fails on 2024 the same way. `use<>` on a function with an `impl Fn(..)`
  argument is refused ("must mention all type parameters in scope"); with a named parameter and `use<F>`, or
  with `AnyElement` as the result, two held results compile.
