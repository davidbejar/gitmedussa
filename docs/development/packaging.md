# Packaging: dmg and Windows installers

CI turns the release executable into one installer per target. All installers are unsigned. The
work is done by `.github/workflows/package.yml` and the scripts in `packaging/`.

## What is built

| Target | File | Tool | Size at 0.0.0 |
|---|---|---|---|
| macOS, Apple Silicon | `gitmedussa-<version>-macos-arm64.dmg` | `hdiutil` (ULMO, LZMA) | 1.8 MB |
| Windows x64 | `gitmedussa-<version>-windows-x64-setup.exe` | Inno Setup 6 | 4.2 MB |
| Windows ARM64 | `gitmedussa-<version>-windows-arm64-setup.exe` | Inno Setup 6 | 4.0 MB |

The version is the `[workspace.package]` version of the root `Cargo.toml`.

### macOS (`packaging/macos/`)

- `build-dmg.sh` builds `gitMedussa.app` (executable, `gitmedussa.icns`, `Info.plist` from
  `Info.plist.in`), ad-hoc signs it with `codesign --force --sign - --timestamp=none` and checks it
  with `codesign --verify --strict`. It then makes a compressed dmg holding the app and an
  `Applications` shortcut. `--deep` is not used: it is deprecated for signing and the bundle has no
  nested code.
- Apple Silicon will not run a binary without at least an ad-hoc signature, which is why the bundle
  is signed even though no identity is used.
- Bundle identifier: `io.github.davidbejar.gitmedussa`. **PROPOSAL, not final.** It is in
  `build-dmg.sh` (`BUNDLE_ID`) and checked in `smoke-test.sh`.
- Minimum macOS 27.0 (`LSMinimumSystemVersion`, and `MACOSX_DEPLOYMENT_TARGET=27.0` in the
  workflow). This is the maintainer's decision of 2026-12-05. GPUI itself would allow 12.0: its
  own Zed workspace at the pinned commit builds with deployment target 12.0. The macOS jobs run
  on the `xcode-27` runner image (macOS 27, Xcode 27), because `macos-latest` is still macOS 26.
- `NSHighResolutionCapable` is true.

### Windows (`packaging/windows/`)

`gitmedussa.iss` is the Inno Setup script. It installs per user to
`%LOCALAPPDATA%\Programs\gitMedussa`, adds a Start menu shortcut and an "Installed apps" entry
(`HKCU`), and uninstalls cleanly. One script serves both architectures through `/DArch=x64|arm64`:
the x64 setup uses `ArchitecturesAllowed=x64compatible`, the ARM64 setup `arm64`. The `AppId` GUID
must never change, because it names the uninstall entry (an upgrade replaces the old install).

Silent install and uninstall (documented Inno switches):

```
gitmedussa-<version>-windows-arm64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
"%LOCALAPPDATA%\Programs\gitMedussa\unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

## Why Inno Setup (Windows installer comparison)

| | Inno Setup 6 | WiX (MSI) | NSIS | MSIX |
|---|---|---|---|---|
| Per user, no administrator | yes, `PrivilegesRequired=lowest` | possible (per-user package), more work | yes | yes, but see signing |
| Start menu shortcut, uninstall entry | built in | yes | yes, by script | yes |
| Native ARM64 | installs ARM64 files natively (`ArchitecturesAllowed=arm64`); the setup stub itself is 32-bit x86 and runs under emulation (see "Not verified") | yes since WiX v4 | the installer is x86; ARM64 payload possible but not an official target | yes |
| Unsigned use | works (SmartScreen warning only) | works (warning) | works (warning) | **does not install without a trusted certificate or developer mode** |
| On GitHub runners | **preinstalled on `windows-latest` and `windows-11-arm`** (InnoSetup 6.7.1 in both runner-image readmes) | WiX 3.14 on `windows-latest` only, not on ARM; v4+ needs a .NET tool install | NSIS 3.10 on `windows-11-arm`, not listed on `windows-latest` | needs SDK tooling |
| Size of result | 4.0 to 4.2 MB (the exe is about 4 MB, so overhead is small) | MSI plus cabinet, larger than the payload by more | small | small |
| Silent install | `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART` | `msiexec /i x.msi /qn` | `/S` | `Add-AppxPackage` |

Choice: **Inno Setup**. It meets every criterion, needs no install step on either runner, and has
one script for both architectures. WiX gives a real MSI (useful for managed deployment), which is
not a need here. MSIX was dropped because unsigned MSIX cannot be installed normally.

Verified from the tool's own documentation (jrsoftware.org Inno Setup help): the `arm64` and
`x64compatible` values of `ArchitecturesAllowed`; `PrivilegesRequired=lowest` runs Setup in
non-administrative install mode; `/VERYSILENT`, `/SUPPRESSMSGBOXES`, `/NORESTART`, `/LOG`; the
uninstaller's `/VERYSILENT`, `/SUPPRESSMSGBOXES`, `/NORESTART`; `AppId` plus `_is1` names the
uninstall key. Runner software: the runner-images readmes for Windows 2025 and Windows 11 ARM64.
The WiX, NSIS and MSIX cells come from the readmes and from general knowledge, not from a
documentation check, because those tools were not chosen. The CI run confirmed on both
architectures that the per-user install, shortcut, `HKCU` entry and uninstall work.

Not verified: that the Inno Setup stub is x86 on ARM64. The reviewer re-read the official
`ArchitecturesAllowed` page: it does not say how Setup itself runs on ARM64, and it describes
`x64compatible` as covering x64 and Arm64 Windows 11. The CI run shows the ARM64 setup installs
and uninstalls on a native ARM64 runner and installs an ARM64 executable, which is the part that
matters.

## What the smoke tests prove, and what they cannot

Every package job installs and starts the result, so a broken installer fails CI.

- macOS (`smoke-test.sh`): mounts the dmg; checks the app, the `Applications` shortcut, the icon,
  `Info.plist` (identifier, version, minimum macOS, high resolution), `codesign --verify --strict`,
  and an arm64 executable; copies the app out of the dmg (what dragging does), verifies it again and
  runs the executable for 6 seconds. On the GitHub runner the window really opened
  (`first frame presented`). Cannot prove: that Gatekeeper accepts the app after a download. The
  runner copy is never quarantined, so the dialog of the next section is not exercised.
- Windows (`smoke-test.ps1`, both architectures): silent per-user install; checks the exe, the
  Start menu shortcut, the `HKCU` uninstall entry (name, version, uninstall string) and that no
  `HKLM` entry exists; reads the PE header to check the installed binary is x64 or ARM64 as
  promised; runs the program for 6 seconds (first frame presented); silent uninstall; checks that exe,
  shortcut and entry are gone. Cannot prove: SmartScreen or Smart App Control behaviour (both act
  on files downloaded from the internet), the wizard's look (silent mode skips it), and behaviour
  on a machine with a different GPU or display set-up than the runners.
- The workflow's `gate` job lets pushes to work branches (`it<n>/**`) build installers only when
  `packaging/**` or the workflow file changed in that push. Pushes to `iteration/**`, pull requests
  to `main` and manual runs always build.

## Icons

`packaging/icons/gitmedussa.icns` and `gitmedussa.ico` are committed. `make-icons.sh` regenerates
them from `docs/design/logo/` using macOS tools (a small AppKit program built with `swiftc` draws the
SVGs on a transparent background, `iconutil`, and `python3` to write the `.ico`). Each size comes from the logo version meant for it (full mark
from 128 px, the 64 px and 32 px versions below) on the `#20242b` tile. macOS icons keep the
standard margin; Windows icons fill the canvas. The tile and mark placement is my choice, not part
of the approved logo: the designer should look at it.

### The icon inside the Windows executable

`crates/gitmedussa/build.rs` embeds `packaging/icons/gitmedussa.ico` and basic version information
(product name, file version) into `gitmedussa.exe`, only when the build target is Windows. The icon
has resource id 1, which is the id GPUI's Windows platform loads for the window and taskbar. The
Start menu, the taskbar and the title bar therefore show the logo, not the generic icon. The smoke
test opens the installed executable as a data file and fails if it has no icon resource with id 1,
so the generic default icon cannot pass. Nobody has yet looked at the result on a real Windows
machine.

## Where artifacts appear and how to get them

Each run uploads three artifacts, `gitmedussa-installer-macos-arm64`,
`gitmedussa-installer-windows-x64` and `gitmedussa-installer-windows-arm64`, each holding one
installer. Open the run on GitHub (Actions, Package), or:

```sh
gh run list --workflow package.yml --branch <branch>
gh run download <run id> --dir installers
```

The files are named with the version. Artifacts expire after the repository's retention period
(90 days by default). Publishing to GitHub Releases is a later step.

## Installing an unsigned build

Release builds are unsigned, so both systems warn. Nothing is wrong with the file; the systems
simply have no publisher identity to trust.

**macOS** (the dmg is ad-hoc signed but not notarised). Per Apple's support page "Safely open apps
on your Mac" (support.apple.com/102445), for macOS Catalina and later with Sequoia screenshots:

1. Open the dmg and drag gitMedussa to Applications.
2. Open gitMedussa. macOS refuses; close the dialog.
3. Open System Settings, then Privacy & Security, scroll down to the Security section, and click
   **Open Anyway** next to the gitMedussa message. Confirm with your password, then click **Open**.

That page does not mention Control-click or right-click, and its steps carry no version caveat. The
Control-click, Open route of older macOS versions is not described there; I could not verify that
Apple removed it in macOS Sequoia. Advanced alternative, not from
Apple's page: `xattr -dr com.apple.quarantine /Applications/gitMedussa.app`. I could not test any
of this here (no downloaded copy was run on a Mac). The Open Anyway steps are confirmed by Apple's
page; the exact wording on macOS 26 is not.

**Windows 11:** Microsoft's SmartScreen page (learn.microsoft.com, Microsoft Defender SmartScreen)
says that a downloaded file that is not on its list of well-known files gets a warning advising
caution. Microsoft's Smart App Control page says that in enforcement mode, "unknown, unsigned code"
is blocked unless Microsoft's app intelligence recognises it or it is signed with a trusted
certificate, and that you can see the state under Settings, Windows Security, App and Browser
Control. Not verified from Microsoft's pages (taken from secondary web articles): the exact buttons
of the SmartScreen window (**More info**, then **Run anyway**), that Smart App Control offers no
override while on, and that turning it off cannot be undone without reinstalling Windows. Smart
App Control may also switch itself off in evaluation mode, which its page describes. On a managed
company PC an administrator may block the installer altogether. Setup needs no administrator
rights.

## What changes when signing is added

- macOS: replace `codesign --sign -` by a Developer ID Application identity with `--options runtime`
  and a timestamp, sign the dmg too, then notarise with `xcrun notarytool submit --wait` and staple
  with `xcrun stapler staple`. Needs an Apple Developer account and secrets in CI. Gatekeeper
  then opens the app without the Open Anyway steps. The smoke test would also verify with
  `spctl --assess`.
- Windows: sign `gitmedussa.exe` before packaging and the setup (and the uninstaller, through
  Inno's `SignTool` directive) with a code-signing certificate or Azure Trusted Signing. The
  warning goes away once the certificate has reputation (immediately for some certificate kinds),
  and Smart App Control accepts a trusted signature. Changing the signing identity also changes how
  upgrades are trusted, but not the `AppId`.
- The application and the installer layout do not change.
