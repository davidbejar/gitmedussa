# The native title bar on Windows

How the dark Windows title bar is made: the system calls, when they run, the colours, Windows 10, the crates and the tests. An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0111](../../decisions/adr/0111-force-the-native-windows-title-bar-dark.md). Moved whole from "Iteration 5: the native title bar on Windows" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

Decided by the maintainer on 2026-12-11 (decision 10 of the iteration 5 interview): force the
system's own title bar dark and colour it to match the application. It is not a self-drawn bar, and
the window keeps its native bar (`appears_transparent` stays false). Everything below that says
"working choice" is the author's, not the maintainer's.

- **Mechanism.** The code is `crates/gitmedussa/src/title_bar.rs`. On Windows it calls
  `DwmSetWindowAttribute` on the window's `HWND` (taken from GPUI's `Window` through
  `raw-window-handle`) with three attributes, in this order: `DWMWA_USE_IMMERSIVE_DARK_MODE` set
  to TRUE (dark bar and light buttons; Windows 10 from build 18985 and Windows 11),
  `DWMWA_CAPTION_COLOR` and `DWMWA_TEXT_COLOR` (Windows 11, build 22000 and later).
- **Why a call of our own.** GPUI at the pinned commit sets only the dark-mode switch, from the
  system's appearance, so a Windows in light mode gets a white bar above the dark interface. It
  never sets the two colours for the main window and has no way to force dark.
- **When it runs.** Once, as the first statement of the closure that builds the window's root view
  (`open_window` in `graph/wiring.rs`), and again from `observe_window_appearance`. GPUI shows the
  window before that closure runs, with its own switch set from the system's appearance, so on a
  Windows in light mode the bar can still be light for a moment: the call narrows that gap and
  cannot close it. A possible follow-up for the maintainer, if a flash is still seen: open the
  window with `show: false` and activate it after the call. It is not built. GPUI re-applies its
  own switch in the handler of the system's theme change (`ImmersiveColorSet`) and only spawns the
  task that tells the observers, so the observer runs after GPUI's call and the bar stays dark.
  GPUI also tells the observers once after the root view is built (`App::open_window_sync`). Test
  windows have no handle (`TestWindow::window_handle` gives `NotSupported`), so the call returns
  at once there. This order is read from the GPUI source, not seen on a Windows machine.
- **Colours (working choice).** The bar takes the colour of the tab strip right below it
  (`theme::background`, `#16181d`) and the title takes the primary text colour (`theme::text`).
  The window border (`DWMWA_BORDER_COLOR`) is left to the system: setting it would be one more
  thing to check on a machine we cannot see. My reading, not seen, is that the system's border
  follows dark mode.
- **Windows 10 (working choice).** The two colour calls fail with an error code and are ignored,
  one by one, without a notice and without a version check. The dark switch still works, so the bar
  is dark with the system's own dark colour. Before build 18985 the switch itself may fail and the
  bar stays light. Not seen on a Windows machine.
- **Crates.** `windows-sys` 0.61.2 (feature `Win32_Graphics_Dwm`) and `raw-window-handle` 0.6,
  both under `cfg(windows)`. Both were already in the lock file; no package is added. `windows-sys`
  rather than `windows`: a flat declaration of one function, no wrapper code, and the core already
  uses it for the file watcher.
- **Tests.** The colour conversion (`COLORREF`, `0x00BBGGRR`, alpha dropped) and the list of
  settings are pure and tested on every platform. A Windows-only test checks the attribute numbers
  against `windows-sys` and that a handle that is not a window gives an error, not a panic. The
  call on a real window is not tested.
- **Things to know on Windows 11 (not seen).** The caption and text colours replace the user's
  setting "Show accent colour on title bars", and may remove the visible difference between an
  active and an inactive window. The folder picker is the system's own dialog and follows the
  system theme, not the application's.
