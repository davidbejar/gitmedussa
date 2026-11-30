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

## Windows: missing VCRUNTIME140.dll (2026-12-01)

- Failure seen: in a clean Windows 11 ARM virtual machine (no Visual C++ redistributable), both `smoke-gpui.exe` and `smoke-slint.exe` (ARM64) refuse to start with "The code execution cannot proceed because VCRUNTIME140.dll was not found." Same cause for both toolkits, so it is not toolkit-specific: Rust's MSVC target links the C runtime dynamically by default.
- Fix: `.cargo/config.toml` in each crate (`spikes/smoke-slint`, `spikes/smoke-gpui`) with `-C target-feature=+crt-static` for `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`. The workflow already runs cargo from inside each crate directory and sets no `RUSTFLAGS`, so the files apply. Neither crate had a `.cargo/config.toml` before, so nothing was merged. No toolkit needed the dynamic CRT; both stay static.
- Check added: `spikes/tools/check_imports.py` (pefile) prints each Windows exe's imported DLLs in the CI log and fails the job if any VCRUNTIME*, MSVCP* or MSVCR* import is present. It reports `api-ms-win-crt-*`/`ucrtbase` imports.
- Result (CI run 46473228913, Windows x64 and ARM64 jobs green): no VCRUNTIME/MSVCP imports, and no UCRT imports at all in any of the four exes.
  - smoke-slint (x64 and ARM64 identical): ADVAPI32, KERNEL32, USER32, api-ms-win-core-synch-l1-2-0, api-ms-win-core-winrt-error-l1-1-0, bcryptprimitives, combase, comctl32, dwmapi, dwrite, gdi32, imm32, kernel32, ntdll, ole32, oleaut32, opengl32, shell32, shlwapi, uiautomationcore, user32, uxtheme.
  - smoke-gpui (x64 and ARM64 identical): KERNEL32, USERENV, advapi32, api-ms-win-core-synch-l1-2-0, api-ms-win-core-winrt-error-l1-1-0, api-ms-win-core-winrt-l1-1-0, api-ms-win-shcore-scaling-l1-1-1, bcryptprimitives, combase, comctl32, d3d11, dcomp, dwmapi, dwrite, dxgi, gdi32, icuuc, imm32, kernel32, ntdll, ole32, oleaut32, shell32, uiautomationcore, user32, winmm.
- Sizes (bytes / KiB). ARM64 before: smoke-gpui 9,750 KB, smoke-slint 10,437 KB. ARM64 after: smoke-gpui 10,121,216 (9,884 KiB), smoke-slint 10,821,120 (10,567 KiB). x64 after: smoke-gpui 11,649,536 (11,377 KiB), smoke-slint 12,111,360 (11,827 KiB); x64 before not recorded. The static CRT added about 130 KiB per exe on ARM64.
- Not verified: that the exes now start in the clean VM. That needs the maintainer to run the new artifacts.
