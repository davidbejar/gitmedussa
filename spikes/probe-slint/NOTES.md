# probe-slint: friction log

Throwaway probe of the Slint toolkit for gitMedussa (see the probe brief and `spikes/probe-core`).
Plain facts, kept as the work went. Machine: Apple M1 Pro, 16 GB, macOS 27, Rust 1.100.1, only
the Xcode command-line tools. Another probe was being built on the same machine at the same
time, so every timing here was taken under that load unless stated otherwise.

## Toolkit and configuration

- `slint = "=1.19.1"` from crates.io (same pin as `spikes/smoke-slint`), default features plus
  `unstable-winit-030`. Licence option: GPL-3.0-only (the crate is
  `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`).
- Default features in 1.19.1: `std`, `backend-default` (winit), `renderer-femtovg` (OpenGL),
  `renderer-software`, `accessibility`, `compat-1-2`, `system-tray`.
- `unstable-winit-030` exposes `slint::winit_030` (`WinitWindowAccessor`,
  `BackendSelector::with_winit_window_attributes_hook`). Needed for two things Slint's own API
  does not cover: files dropped from the OS (winit `WindowEvent::DroppedFile`) and forcing the
  window theme (dark title bar on Windows). The module is documented as unstable and may change
  in a minor release.
- UI in `ui/app.slint`, compiled by `build.rs` with `slint-build =1.19.1` (the way a real
  application is set up; the smoke test used the inline `slint!` macro).
- Widget style pinned to `fluent-dark` in `build.rs`, so std-widgets look the same on both
  systems instead of following the OS theme.
- Fonts embedded with `import "../fonts/....ttf";` in the `.slint` file: Inter 4.1 (static
  Regular, Medium, SemiBold, Bold from `extras/ttf` of the official release zip) and JetBrains
  Mono 2.304 Regular (official release zip). Licences: `fonts/Inter-LICENSE.txt`,
  `fonts/JetBrainsMono-OFL.txt` (SIL OFL 1.1).

## Direct dependencies and licences

| Crate | Version | Licence | Why |
|---|---|---|---|
| slint | =1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 (GPL-3.0-only used) | The toolkit |
| probe-core | path | GPL-3.0-only | Shared data core |
| memory-stats | 1.2.0 | MIT OR Apache-2.0 | Physical memory, as the brief prescribes |
| slint-build (build) | =1.19.1 | same as slint | Compiles `ui/app.slint` |
| i-slint-backend-testing (dev) | =1.19.1 | same as slint | Headless testing backend for the test-first behaviour |

## What I learned before writing code (documentation and source)

- The registry sources of the Slint crates have no `src/` directory (files at the crate root).
- The `slint` crate ships an agent skill (`skills/slint/SKILL.md` and `guidance/`) with a short,
  accurate list of gotchas (units, `\{}` interpolation, layouts, `ContextMenuArea`,
  `FocusScope`). It was useful and current for 1.19.
- `ContextMenuArea` is shown as a native OS menu on macOS and Windows (through the `muda`
  crate) unless the environment variable `SLINT_NO_MUDA` is set; then Slint draws it with the
  widget style. There is no Cargo feature to turn muda off for context menus; the source says the
  variable is "the only way to exercise these code paths on macOS and Windows"
  (`i-slint-backend-winit/muda.rs`).
- Renderer: the default build tries femtovg (OpenGL), then the software renderer. Skia is tried
  first only if compiled in. There is no public API that tells which renderer was chosen; the
  rendering notifier's `GraphicsAPI` argument tells the graphics API (see Renderer below).
- Skia and the static C runtime on Windows: `skia-bindings 0.157.0` downloads prebuilt Skia
  binaries whose cache key gets a `-static` suffix when `+crt-static` is set
  (`build_support/binary_cache/binaries.rs`). The release `0.157.0` of `rust-skia/skia-binaries`
  has no `-static` asset for any Windows target (checked with `gh api`), so Skia on Windows with
  the project's static C runtime means a full Skia source build (Python, LLVM/clang, ninja; the
  Slint docs also list Visual Studio 2022 and path-length workarounds). Skia with the dynamic C
  runtime brings back the VCRUNTIME140.dll failure recorded in `spikes/NOTES.md`.
- Slint docs (backends and renderers page) on macOS: Skia fails to build with only the
  command-line tools ("xcrun: error: unable to lookup item 'PlatformVersion'"); the fix needs
  full Xcode. That is this machine.
- Testing: `i-slint-backend-testing` is an "internal" crate whose README says applications
  should not use it directly, yet it is the documented way to test (`init_no_event_loop`,
  `init_integration_test_with_mock_time`, `mock_elapsed_time`, `ElementHandle`). The
  `ElementHandle` queries (by id, type, label) need element debug info compiled in
  (`SLINT_EMIT_DEBUG_INFO=1` at build time or `with_debug_info` in `slint-build`). Without it,
  a test can still drive the window with `slint::Window::dispatch_event` (public
  `slint::platform::WindowEvent`) and read exported properties.
- The paid "Slint system testing" product is not used. `system-testing` and `mcp` are Cargo
  features of the GPL crates too, but they talk to an external test driver; not used.
- `ScrollView` (and so `ListView`) sets `mouse-drag-pan-enabled: false` on its `Flickable`, so a
  mouse press-and-drag on a row does not scroll the list.

## Build-and-fix rounds

1. Step 1 (window, fonts, static layout): built at the first attempt, 1 min 01 s release from a
   cold target directory (registry already warm from the smoke test). Warning, harmless:
   `stripping debug info with rust-objcopy failed` (known from the smoke test). The toolbar
   glyphs ↶ ↷ ⑂ rendered as empty boxes: Inter has no such glyphs and femtovg did not fall back
   to a system font for them.

## Feature status

(filled in as the work goes)
