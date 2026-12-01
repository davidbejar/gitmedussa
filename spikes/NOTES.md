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

## Windows smoke test in the maintainer's VM (2026-12-01)

Smoke test result in the maintainer's Parallels Windows 11 ARM VM: both smoke-gpui.exe and smoke-slint.exe (ARM64, static C runtime, run 46473228913) open their window and render text correctly; the first builds failed only because VCRUNTIME140.dll was missing. Both show the standard light Windows title bar.

## Probe core: fixtures, layout and snapshot (2026-12-01)

`spikes/probe-core` (library `probe_core`, binary `probe-fixture`), see its README. Measured on the same Mac (Apple M1 Pro, macOS 27, Rust 1.100.1, Apple Git 2.54.0), release build, warm file cache, repositories in a `mktemp -d` directory outside this repository. Bench figures are three runs of `probe-fixture bench` per case; ranges are min to max of those runs.

Test suite: 56 tests (43 unit, 12 integration, 1 doc test), all passing, about 3 s.

Fixture (seed 1, defaults): 100,000 commits, 10,795 merges (40 octopus), 2 roots, 400 local branches (84 never merged), 247 remote branches, 36 tags, 40 authors, 507 ref chips after collapsing local and remote twins.

| Measure | Value |
|---|---|
| Generation, with commit-graph | 8.2 s (fast-import and pack-refs 7.5 s, `commit-graph write` 0.7 s); a first run took 10.0 s |
| Generation, without commit-graph | 7.2 s |
| Same seed, both repositories | Identical commit ids (`main` = `0a74e4b`) |
| Time to first row, topo order, commit-graph | 72 to 76 ms (one cold first run 178 ms) |
| Time to first row, date order, commit-graph | 56 to 67 ms |
| Time to first row, topo order, no commit-graph | 487 to 637 ms |
| Time to first row, date order, no commit-graph | 510 to 525 ms |
| Total walk (all four cases) | 0.65 to 0.85 s; the commit-graph does not shorten it, because author and subject formatting (about 6.5 µs per commit) dominate |
| Build after the walk (parents to rows, chips, layout) | 12 to 17 ms |
| Lane layout alone | 4.4 to 4.7 ms topo, 3.0 to 3.2 ms date |
| Memory per commit in the snapshot | 49.0 bytes without text, 95.7 with text (topo); 48.6 and 95.4 (date) |
| Snapshot file | 9,568,810 bytes topo (95.7 bytes per commit), 9,536,782 date; written in 3.5 to 5.6 ms |
| Snapshot load (one read, decode, validate; median of 7) | 2.1 to 2.4 ms topo, 1.7 to 3.0 ms date |
| Lane width, topo order | widest 157 lanes, mean 119.2 |
| Lane width, date order | widest 42 lanes, mean 36.7 |
| `rows()` for 60 rows, reused buffer, 1,214 starts, topo | min 6.9 to 8.1 µs, median 36 to 37 µs, p95 63 to 65 µs, max 88 to 116 µs (one outlier of 367 µs) |
| Same, starting one row before a checkpoint (longest replay), topo | median 60 to 62 µs |
| Same, date order | median 24 to 25 µs, p95 40 to 41 µs |
| `snapshot.rows()` allocating a fresh window, topo | median 38 to 43 µs |
| Find by 7-digit SHA prefix (linear scan) | 156 to 173 µs |
| Peak resident memory of the whole `bench` process | 45 to 58 MB (includes the walk and building, not the steady state) |
| Snapshot bytes with and without commit-graph | Identical (same SHA-256), so Git's order does not depend on the commit-graph here |
| Diff fixture (seed 1) | 20,099 lines, 12 files, 988,900 bytes, longest line 10,062 bytes |

Observations:

- Date order is much narrower than topo order on this fixture (mean 37 against 119 lanes), the opposite of the research's Linux result (date order 2.8 times wider there). Topo order prints each line of history as a block, so the 84 never-merged branches hold lanes from their printed tips down to their fork points. Which order the probes use is a choice for the maintainer; both snapshots are produced.
- The layout's arithmetic is not a bottleneck (under 5 ms for 100,000 commits). The time to first row is decided by the commit-graph, as the research said. The total walk is decided by reading authors and subjects.
- `rows()` for 60 rows costs about 0.04 ms at the median and under 0.07 ms at p95, under 1 % of a 120 Hz frame (8.3 ms). The slowest single call measured was 0.37 ms, about 4 % of such a frame.
- Not measured: the effect of `GIT_FLUSH=0` against Git's default per-record flushing, cold-cache numbers after a reboot, and any Windows number on a physical PC.

### CI rounds (spike-core.yml)

Round 1 (run 46548922145, pull request #11): all three jobs passed with no fixes; each job took 1 to 2 min. Git on the runners: 2.56.1 on macOS (Homebrew, `/opt/homebrew/bin/git`) and 2.56.1.windows.1 on both Windows runners (MSYS2 paths `/ucrt64/bin/git` and `/clangarm64/bin/git`). All 56 tests passed on every platform. The two snapshots and the diff are byte-identical on all three platforms and identical to the files generated on the Mac above (SHA-256 `2927e2af…` topo snapshot, `256f995b…` date snapshot, `4cc0c9d1…` diff). Artifacts: `probe-fixtures-macos-arm64`, `probe-fixtures-windows-x64`, `probe-fixtures-windows-arm64`.

One `bench` run per case on hosted runners (shared, noisy machines; indicative only):

| Measure | macOS arm64 | Windows x64 | Windows arm64 |
|---|---|---|---|
| Generation, 100,000 commits (import, commit-graph) | 11.6 s (10.6, 1.0) | 6.9 s (6.2, 0.7) | 9.5 s (8.6, 0.9) |
| First row, topo, commit-graph | 78 ms | 89 ms | 109 ms |
| First row, date, commit-graph | 113 ms | 79 ms | 107 ms |
| First row, topo, `core.commitGraph=false` | 593 ms | 510 ms | 529 ms |
| Total walk, topo | 0.89 s | 0.75 s | 0.82 s |
| Layout, topo / date | 8.8 / 3.4 ms | 6.1 / 3.5 ms | 5.9 / 3.4 ms |
| Snapshot load (median of 7) | 4.0 ms | 4.6 ms | 4.8 ms |
| `rows()` 60 rows, topo, median / p95 / max | 62 / 179 / 601 µs | 46 / 83 / 141 µs | 47 / 82 / 147 µs |
| `rows()` 60 rows, date, median / p95 | 27 / 44 µs | 28 / 46 µs | 27 / 43 µs |
| Peak resident memory of `bench` | 53 MB | 33 MB | 36 MB |

Later pushes to pull request #11 changed only documentation and one helper (`Snapshot::into_static`); they re-ran the workflow, and the pull request's checks show those runs.
