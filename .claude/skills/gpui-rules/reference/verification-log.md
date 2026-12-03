# How the rules were checked, what was dropped, what is unproven

Checked on 2026-12-03 against Zed commit `7ac54b354902618be46dccf90c06edffdf0b87dd`, read from
cargo's git checkout. Re-run `python3 -I .claude/skills/gpui-rules/check-citations.py` whenever the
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
| P1 | A, B |
| P2 | A, B |
| P3 | A, B |
| P4 | A, B |
| P5 | A |
| P6 | A, B |
| P7 | A |
| P8 | C |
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
| A1 | A |
| A2 | A, B |
| A3 | A, B, E |
| A4 | A |
| A5 | A, B |
| A6 | A, B |
| A7 | A |
| A8 | A, C |
| A9 | A, B |
| I1 | A, B |
| I2 | A, B |
| I3 | B |
| I4 | B |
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
- "Application menus (`cx.set_menus`) and the macOS menu bar": `examples/set_menus.rs` exists;
  nothing in the probe. Dropped; read the example when needed.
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
