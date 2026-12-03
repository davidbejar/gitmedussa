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

## Kinds of evidence behind the rules

- **Read in the pinned source, behaviour obvious from the code or its doc comment:** T1, T3, T4,
  S1 to S6, E1 to E7, R2 to R8, L1 to L3, L5, L6, P1 to P5, P7, Y1 to Y4, K1, K2, K3, K5 to K7,
  M1, M2, M4 to M8, A1, A2, A4 to A5, A7, A9, I1, I2, W1, W2, X3 to X5.
- **Proven by the probe running (code that compiles and tests that pass), also read in source:** L1,
  L3, L6, P1 to P4, K4, M2 to M5, I2, I3, X1 to X3, X5.
- **From the probe's notes only (measured or reported, not re-derived here):** F1, F2, F4, F5, P8, A8,
  W3 to W7, the anti-pattern table rows that cite rounds 3 to 8.
- **Guidance, not a fact about GPUI:** R1, F3, F6, X2, X6, X7, T2, T6.
- **Read but not proven by running anywhere:** E8 (`Entity::cached`), L2's `list()` alternative,
  K3's `KeyBinding::load` route to `secondary-`, A3's `background_spawn` (exists; the probe used a
  thread), A6 (when exactly `defer` runs relative to presenting), W5 (the Windows dark title bar was
  compiled by CI but never seen).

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
4. The probe's belief that `cx.defer` callbacks run after `present()` is **not** confirmed: the source
   says "at the end of the current effect cycle" (A6).

## Rules I considered and dropped (could not verify, or not for this product)

- "GPUI re-renders only the notified view" and "child views are not re-rendered unless they notify":
  true only for `Entity::cached` (E8); for uncached views I found no source statement and did not
  read the draw loop to the end. Dropped as a general rule.
- "Use `cx.observe_global` / `Global` for app-wide state": exists in the source but nothing in the
  probe or the product plan uses it, and I did not read its semantics through. Dropped.
- "Use GPUI's `gpui_tokio` for async I/O": the crate exists; not read, not part of the plan (Git
  work is a long-lived `git` process). Dropped.
- "Animations with `with_animation`": in `gpui:src/elements/animation.rs`, not read through; the
  product's idle rule (F2) argues for few animations. Dropped.
- "Application menus (`cx.set_menus`) and the macOS menu bar": `examples/set_menus.rs` exists;
  nothing in the probe. Dropped; read the example when needed.
- "Tooltips, scrollbars, popup menus have ready-made GPUI parts": false at the pin (they live in
  Zed's `ui` crate); recorded as L7 and T6 instead.
- Rules about `gpui-component`, `AprilNEA/gpui-skills` and `longbridge/gpui-component` skills: out
  of scope by the brief. Not read for claims.
- "Windows: how title bar, resize and caption buttons behave when drawn by the app": probe did not
  attempt it. Dropped.
- "Memory and CPU cost of `deferred`, `anchored`, `occlude`": not measured. Dropped.
- Per-frame cost numbers other than the probe's own. Dropped.
