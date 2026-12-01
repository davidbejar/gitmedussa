# probe-gpui friction log

Plain facts, kept as the work went. Machine: Apple M1 Pro, 16 GB, macOS 27, Rust 1.100.1, Xcode
command-line tools only. The Slint probe was being built in the same checkout at the same time, so
every timing here may have been taken under load from the other build.

## Toolkit

- GPUI from git, `zed-industries/zed` at `7ac54b354902618be46dccf90c06edffdf0b87dd` (the smoke
  test's pin, unchanged), crates `gpui` (default features) and `gpui_platform` (`font-kit`; on
  macOS also `runtime_shaders`, because there is no `metal` compiler here). `[patch.crates-io]` for
  `async-task` and `calloop` copied from the smoke crate (from Zed's workspace).
- `Cargo.lock` was seeded from `spikes/smoke-gpui/Cargo.lock` so that the crates.io versions are
  the ones already known to build; cargo then only added the probe's own dependencies.
- Renderer: Metal on macOS, DirectX 11 on Windows, by platform. GPUI has no API that reports it:
  `Window::gpu_specs()` is documented as "Currently returns None on Mac and Windows". The bench
  JSON therefore says the renderer is assumed.

## Build-and-fix rounds

1. Skeleton (empty `main`), clean release build: 1 min 30 s (registry and Zed git checkout already
   in the cargo cache from the smoke test; the other probe may have been building).
2. Step 1: `unicode_segmentation` not a direct dependency (the input code copied from GPUI's example
   uses it). Added `unicode-segmentation = "1.13"` (already in the graph). 1 minute.
3. Step 1 at run time: panic `InvalidKeystrokeError { keystroke: "secondary-a" }`. I had assumed a
   platform-neutral `secondary-` modifier in keystroke strings; it does not exist in this
   version's parser. Fixed with `cmd-` on macOS and `ctrl-` elsewhere via `cfg`. Then a
   borrow error from `&format!(..)` passed to `KeyBinding::new` (it wants a `&str` that outlives the
   call); replaced with string literals. 5 minutes.

## Documentation gaps and source reading

- The README tells external apps to use `version = "*"`, but crates.io has only the old `gpui`
  0.2.2 and no `gpui_platform` (already in `spikes/NOTES.md`).
- There is no text input element in `gpui`. The only reference is the 912-line example
  `crates/gpui/examples/input.rs`; Zed's own inputs are built on its `editor` crate. The probe's
  filter field is that example adapted (`src/text_input.rs`, Apache-2.0).
- API surface was learned from the source and the examples in the cargo checkout
  (`examples/uniform_list.rs`, `drag_drop.rs`, `popover.rs`, `testing.rs`, `input.rs`,
  `src/elements/*.rs`, `src/window.rs`, `src/app/test_context.rs`). There is no API reference
  beyond rustdoc comments.

## Features

(Filled in as each step lands.)
