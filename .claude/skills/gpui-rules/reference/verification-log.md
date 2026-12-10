# How the rules were checked, what was dropped, what is unproven

Checked on 2026-12-03 against Zed commit `7ac54b354902618be46dccf90c06edffdf0b87dd`, read from
cargo's git checkout. Re-checked on 2026-12-10 against `0b8d056a5f11bb26f25ab3370523102612b20d84`,
the pin since then (see "Pin move to 0b8d056" at the end). Re-run `python3 -I .claude/skills/gpui-rules/check-citations.py` whenever the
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
- **B**: shown by the probe's code or tests, which compile and pass on the pin (macOS, and Windows
  x64 and ARM64 on CI); also read in the source where A is listed.
- **C**: rests on the probe's notes or the probe-results document (measured or reported there), not
  re-derived here. The figures are from one machine under some load.
- **D**: guidance for this project, not a statement about GPUI.
- **E**: read in the source but never run by anyone (no probe code, no test uses it).

`check-citations.py` fails if a rule in `SKILL.md` has no row in this table.

| Rule | Classes |
|---|---|
| T1 | A, C |
| T2 | C, D |
| T3 | A, C |
| T4 | B |
| T5 | B |
| T6 | C |
| S1 | A, B |
| S2 | A, B |
| S3 | A |
| S4 | A, B |
| S5 | A, B |
| S6 | B |
| S7 | A, B, E |
| S8 | A, C, E |
| S9 | A, D |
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
| R3 | A, C |
| R4 | A, B |
| R5 | A, C |
| R6 | A, B |
| R7 | A, C |
| R8 | A, B |
| L1 | A, B |
| L2 | A, E |
| L3 | A, B |
| L4 | B, D |
| L5 | A, B |
| L6 | A, B |
| L7 | A, C |
| L8 | A |
| L9 | A, E |
| L10 | A, D, E |
| L11 | A, E |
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
| K6 | B |
| K7 | A |
| M1 | A, B |
| M2 | A, B |
| M3 | B, C |
| M4 | A, B |
| M5 | B |
| M6 | A, B |
| M7 | A, B |
| M8 | A, C |
| M9 | A, E |
| M10 | A, B |
| M11 | A, B |
| M12 | A, B |
| A1 | A |
| A2 | A, B |
| A3 | A, B, E |
| A4 | A |
| A5 | A, B |
| A6 | A, B |
| A7 | A |
| A8 | A, C |
| A9 | A, B |
| A10 | A, B, E |
| A11 | A, B, C, D |
| A12 | A, B, D |
| I1 | A, B |
| I2 | A, B |
| I3 | B |
| I4 | B |
| I5 | A, B |
| W1 | A, C |
| W2 | A, C |
| W3 | B, C |
| W4 | B |
| W5 | C, E |
| W6 | B, C |
| W7 | C |
| F1 | C |
| F2 | C, D |
| F3 | C, D |
| F4 | C |
| F5 | C, D |
| F6 | C, D |
| X1 | A, B |
| X2 | B, D |
| X3 | A, B |
| X4 | A |
| X5 | A, B |
| X6 | A, D |
| X7 | D |
| X8 | A |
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
   "test-support")))`. (`gpui:src/elements/div.rs#Selectors are only recorded in debug builds`)
3. **`docs/key_dispatch.md` is out of date** for `on_action` (closure takes the view); the method
   signature is `Fn(&A, &mut Window, &mut App)`. (`gpui:src/elements/div.rs#pub fn on_action<A: Action>`)
4. The probe's belief that `cx.defer` callbacks run after `present()` is **confirmed for frames drawn by
   the platform's frame callback**, which wraps `draw()` and `present()` in one update whose end runs
   the deferred effects. It does **not** hold for the first draw inside `open_window`, which has no
   `present()` (A6). The probe arms its first-rows hook after `open_window`, so its figures are not
   affected. (Reviewer's correction: the first version of this log called the belief unconfirmed.)
5. **`prevent_default` is on `Window`**, not on `cx` as the comment in `div.rs` says (K5).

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
  - How long a job may block the background executor's threads (GCD queue, Windows pool; A10).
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
