# Smoke-test friction log

Machine: Apple M1 Pro, macOS 27, Rust 1.100.1 (stable; `cargo` not on PATH, so every command was prefixed with the toolchain bin directory). Only Xcode command-line tools installed: `xcrun -f metal` fails ("unable to find utility metal"), no `xcodebuild`.

## Slint

- Version: `slint = "=1.19.1"` (latest on crates.io on 2026-11-30), default features. Licence option: GPL-3.0-only (the crate is `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`; no choice is needed in Cargo, the app is GPL-3.0-only).
- Obtained from crates.io. UI declared inline with the `slint!` macro (no build.rs).
- Clean release build on this Mac: 51 s (`cargo clean`, then `cargo build --release --locked`). Binary: 13,284,952 bytes (about 12.7 MiB). Clean target dir was about 800 MiB.
- Build-fix rounds on the Mac: 3, all trivial.
  1. `--locked` failed because no Cargo.lock existed yet. Fixed by building once without `--locked`.
  2. `slint::VERSION` does not exist in 1.19.1. Fixed by hardcoding "1.19.1" in the text.
  3. Warning: `slint!` without `#[edition = "1.19"]`. Fixed by adding the attribute.
- Workaround needed: none. No Xcode or Metal needed.
- Renderer: Slint has no public API to ask which renderer was chosen. Default features use the winit backend with femtovg (OpenGL) first and the software renderer as fallback, read from the source of `i-slint-backend-winit` 1.19.1. The window text states this default; it is not an observed value. On macOS the window rendered correctly. Whether OpenGL or the fallback was used was not verified.
- Launch on the Mac: process alive after 5 s, no output on stdout/stderr, screenshot taken and showed the correct window (title, #16181d background, three centred lines). The Dock/menu name showed "smoke-slint" (the crate name), not the window title.

## GPUI

- Pinned: git dependency on `zed-industries/zed` at `rev = "7ac54b354902618be46dccf90c06edffdf0b87dd"` (head of main on 2026-11-30), crates `gpui` and `gpui_platform`.
- Why git and not crates.io: crates.io has `gpui` 0.2.2 only, which is old, and `gpui_platform` (the entry point `gpui_platform::application()` that the current README tells external apps to use) is not on crates.io at all. The README says "version = *" for both but only the git source has the current layout. The crates are Apache-2.0; the Zed repository itself is mixed-licence (GPL for the editor), which has not been checked for implications.
- Obtained: git clone of the whole Zed repository by cargo at build time (large download; the lock file pins many git dependencies).
- Clean release build on this Mac: 2 min 56 s (first build, cold registry and git cache, which includes downloads; a warm re-clean was not measured). Binary: 10,513,032 bytes (about 10.0 MiB).
- Build-fix rounds on the Mac: 0 after writing the code once. No compile errors.
- Workarounds:
  - Xcode/Metal question: the `metal` compiler is missing here. The current source has a `runtime_shaders` feature on `gpui_platform` (forwarded to `gpui_macos` and `gpui_apple`), which compiles shaders at runtime instead of at build time. Enabled for macOS only via a target-specific dependency. The build succeeded without Xcode, so this works. Whether the build would also work without that feature was NOT tested (it probably fails without the metal compiler, but that is an assumption).
  - `[patch.crates-io]` for `async-task` and `calloop` copied from the Zed workspace root at the pinned commit, because a git dependency does not inherit patches. Whether they were strictly needed was not tested.
  - The platform-specific duplicate `gpui_platform` dependency (with `runtime_shaders`) is a Cargo feature-unification trick; it works but is slightly unusual.
- Renderer: GPUI does not expose it as a value. On macOS it is Metal (README: "On macOS, GPUI uses Metal"); on Windows the source says DirectX (the line in the window says "DirectX 11" by platform; this was not verified against the source for the exact version and was not observed on Windows). The window text is chosen by `cfg!`, not queried.
- Launch on the Mac: process alive after 5 s, no output, screenshot showed the correct window and text. Window title showed correctly.
- Warning in both builds: `stripping debug info with rust-objcopy failed` (`libLLVM.dylib` not found in the rustup toolchain). Harmless, binaries were produced.

## CI (GitHub Actions, PR #10)

Round 1 passed for all three targets, both toolkits, no fixes needed. Windows ARM64 used the native hosted runner `windows-11-arm` (free for public repositories). Wall time per job: Windows x64 about 8 min, Windows ARM64 about 10 min, macOS about 8.5 min (macOS job started late: it sat in the queue for about 10 min). Windows apps were built, not run: nobody has yet started them on Windows, including in the Parallels ARM VM with virtualised graphics. That is the open question for the maintainer.
