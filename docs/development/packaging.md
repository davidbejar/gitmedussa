# Packaging: dmg and Windows installers

How the installers are made, tested and published as a release, and how to open an unsigned one. It is for the maintainer and for anyone who wants to build or inspect an installer; [making a release](release.md) is the short version. A **dmg** is the macOS disk image that holds the application. **Unsigned** means the installer carries no publisher certificate, so the operating system warns before it runs. **CI** is GitHub's automatic build of every pull request into `main`.

CI turns the release executable into one installer per target. All installers are unsigned. The
work is done by `.github/workflows/package.yml` and the scripts in `packaging/`.

## What is built

| Target | File | Tool | Size, first build (version 0.0.0) | Size of the CI artifact, 0.4.1 |
|---|---|---|---|---|
| macOS, Apple Silicon | `gitmedussa-<version>-macos-arm64.dmg` | `hdiutil` (ULMO, LZMA) | 1.8 MB | 2,765,912 bytes |
| Windows x64 | `gitmedussa-<version>-windows-x64-setup.exe` | Inno Setup 6 | 4.2 MB | 4,975,629 bytes |
| Windows ARM64 | `gitmedussa-<version>-windows-arm64-setup.exe` | Inno Setup 6 | 4.0 MB | 4,673,797 bytes |

The first sizes were measured when the packaging was first built, at version 0.0.0, and have not
been measured again. The last column is the size of the zipped artifact that the Package run
48750365060 (commit `4726873`, 2026-12-11) uploaded for each target, as the GitHub API reports it.
It is the size of the archive, not of the installer file inside it, so the two columns are not
exactly comparable.

The version is the `[workspace.package]` version of the root `Cargo.toml`.

### The third-party notices file (`packaging/notices/`)

Every installer puts `THIRD-PARTY-NOTICES.txt` beside the program (ADR-0134): the crates compiled
into that target's build with their licence and notice texts, the Rust standard library, code from
others inside a crate, and gitMedussa's own licence. `notices.py --target <triple> --output <file>`
makes it after the release build; it is not committed. It needs only `python3` and cargo.

- The crates are those of `cargo tree` for `gitmedussa` on the target, without dev dependencies,
  build dependencies and procedural macros.
- The texts are the licence and notice files each crate carries. A crate that carries none has an
  entry in `supplement.json`, for its exact version, with texts copied from its repository into
  `texts/`. **A shipped crate with no text fails the build of the installer.**
- After a dependency change: `python3 packaging/notices/notices.py --check` (all three targets;
  CI runs it in the Dependencies workflow). It names each crate that needs an entry, each entry no
  build uses any more, and says when the list of build-only crates is out of date
  (`notices.py --write-page` writes [that page](../security/third-party-software.md)).
  The two need macOS or Linux: for the build-only list the script runs `cargo tree` once per target
  with a stand-in compiler that names that target as the machine, since Cargo takes build
  dependencies for the machine it runs on.
- A new entry is read from the crate's repository at the commit in its `.cargo_vcs_info.json`, given
  as `from`. Where that commit holds no licence text, the text is taken from another commit: `from`
  names it, or `also_from` does beside the crate's own commit.
- The `extra` entries of `supplement.json` are for code copied from elsewhere inside a crate, whose
  notice is not in the crate's licence files. They are kept by hand and no check finds a new one:
  after a move of the GPUI pin, and after a dependency change, read the new code for such notices
  (`futures-channel`'s queue has its own only in `src/mpsc/queue.rs`).

### macOS (`packaging/macos/`)

- `build-dmg.sh` builds `gitMedussa.app` (executable, `gitmedussa.icns`,
  `THIRD-PARTY-NOTICES.txt` in `Contents/Resources`, `Info.plist` from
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
`%LOCALAPPDATA%\Programs\gitMedussa` (the program and `THIRD-PARTY-NOTICES.txt` beside it), adds a Start menu shortcut and an "Installed apps" entry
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
  the notices file, `Info.plist` (identifier, version, minimum macOS, high resolution), `codesign --verify --strict`,
  and an arm64 executable; copies the app out of the dmg (what dragging does), verifies it again and
  runs the executable for 6 seconds. On the GitHub runner the window really opened
  (`first frame presented`). Cannot prove: that Gatekeeper accepts the app after a download. The
  runner copy is never quarantined, so the dialog of the next section is not exercised.
- Windows (`smoke-test.ps1`, both architectures): silent per-user install; checks the exe, the
  notices file, the Start menu shortcut, the `HKCU` uninstall entry (name, version, uninstall string) and that no
  `HKLM` entry exists; reads the PE header to check the installed binary is x64 or ARM64 as
  promised; runs the program for 6 seconds (first frame presented); silent uninstall; checks that exe,
  shortcut and entry are gone. Cannot prove: SmartScreen or Smart App Control behaviour (both act
  on files downloaded from the internet), the wizard's look (silent mode skips it), and behaviour
  on a machine with a different GPU or display set-up than the runners.
- The workflow's `gate` job lets pushes to work branches (`it<n>/**`) build installers only when
  `packaging/**` or the workflow file changed in that push. Pushes to `iteration/**`, pull requests
  to `main`, manual runs and calls from the release workflow always build.

## Icons

`packaging/icons/gitmedussa.icns` and `gitmedussa.ico` are committed. `make-icons.sh` regenerates
them from `docs/design/logo/` using macOS tools (a small AppKit program built with `swiftc` draws the
SVGs on a transparent background, `iconutil`, and `python3` to write the `.ico`). Each size comes from the logo version meant for it (full mark
from 128 px, the 64 px and 32 px versions below) on the `#20242b` tile. macOS icons keep the
standard margin; Windows icons fill the canvas. The tile and mark placement is a working choice of the packaging author, not part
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
(90 days by default). Releases are published by the release workflow (next section).

## Releases

From 0.4.1 on, pushing a tag `v<version>` publishes a GitHub release. The workflow is
`.github/workflows/release.yml`; its logic is in `packaging/release/release.sh`, tested by
`packaging/release/test-release.sh` (run by the `bench-tools` job of CI).

### Trigger

Only a pushed tag of the form `v<major>.<minor>.<patch>`, digits only (for example `v0.4.1`).
GitHub runs the workflow file of the tagged commit, so a tag on a commit without
`release.yml` starts nothing. The tag `v0.4.0` (annotated, on GitHub, on commit `e7dfba7`) is such
a tag: it has no release and never gets one. The script also refuses any version below 0.4.1.

### What it checks, before building

The `check` job (read-only):

1. The tag has the exact form `v<digits>.<digits>.<digits>` (no leading zeros) and equals `v` plus
   the `[workspace.package]` version of `Cargo.toml` at the tagged commit; the version is 0.4.1 or
   later.
2. The tag on GitHub names the commit that was checked out (an annotated tag is followed to its
   commit).
3. That commit is on `main`'s own line: the tip of `origin/main` or one of its first parents. The
   merge commits and squashed commits that pull requests leave on `main` are on that line; a
   commit of a work branch that was merged in is not, and cannot be released.

`release.sh` reads the tags and `main` from GitHub without a token (the checkout keeps no
credentials). That works only while the repository is public.

### What it builds

The `build` job calls the Package workflow (`package.yml`, through its `workflow_call` trigger)
with `release: true`: the same three installers and smoke tests as on every pull request. The
called workflow runs inside the tag-push run, so its checkout is `github.sha`, the tagged commit
that the `check` job compared with the tag on GitHub; `GITMEDUSSA_COMMIT` is that commit. Both the
`check` job and the release build fail unless the checked-out commit (`git rev-parse HEAD`) is the
run's commit (`$GITHUB_SHA`), so the installers are built from the commit that was checked, not
only by the way `actions/checkout` works. The release flag also makes the gate let the build
through and leaves out the cargo cache, so a published installer never depends on a cache written
by another run.

No input of `package.yml` names a commit to check out. `package.yml` can also be started by hand
(`workflow_dispatch`), and the two triggers share the `inputs` context: a checkout taken from an
input would let a manual run on `main` build code that the input names, in `main`'s cache scope
(CodeQL rule `actions/cache-poisoning/poisonable-step`). `tools/test_workflows.py`, run by the
`bench-tools` job, reads the workflows as text. It fails if a workflow that can be started by hand
(`workflow_dispatch` in any form: a key, quoted or not, a list or a single word after `on:`), or
any workflow it calls (quoted or not), has an `actions/checkout` step whose `ref:` or
`repository:`, in block or flow style, is anything other than none, `github.sha`, `github.ref`
or `github.event.pull_request.head.sha`. That covers an input, `env.` and a step output alike,
without tracing where a value comes from. Limit: a checkout done by hand inside a `run:` script
(`git checkout`, `git fetch`) is not seen; GitHub's CodeQL scan of the pull request is the second
net for that. The same test checks that the release is marked as one, that its build skips the
cargo cache and passes the gate, and that both commit checks above exist, run before any build
step and, in `package.yml`, only for a release.

### What it publishes

The `publish` job is the only one with a write token (`contents: write`). It:

1. checks the downloaded files are exactly the three installers of the version, none empty, and
   writes `SHA256SUMS` for them;
2. refuses to go on if a **published** release for the tag already exists (it is never overwritten);
   deletes every **draft** for the tag. A failed earlier run leaves such a draft; a draft made by
   hand for the tag is deleted too, so do not prepare release notes in a draft for the tag;
3. creates a draft release from the existing tag (`gh release create --draft --verify-tag`, so it
   never creates a tag), titled `gitMedussa <version>`, marked pre-release below 1.0.0, with the
   three installers and `SHA256SUMS`, and notes: the files, that they are unsigned and how to open
   them (including that Smart App Control, when on, blocks them with no way round), a link to the
   roadmap at the tag, then GitHub's generated change notes;
4. reads the draft back: exactly the four files, all uploaded, none empty; the title; and every
   hand-written line on unsigned installers in the notes. It checks the tag still names the built
   commit, and only then publishes the draft;
5. reads the published release back by its tag and checks that it is the same release, no longer a
   draft, and holds its four files again.

A failure at any step before the last leaves at most a draft, which only people with write access
can see.

Two of these reads come right after a write, and GitHub can answer them a moment late: the list
that must show the new draft (step 3 to 4), and the read by tag after the draft is made public
(step 5). Each is tried up to 10 times, 3 seconds apart, so up to 27 seconds of waiting, and every
wait prints one line saying what it waits for. A failing call counts as a try.

- The list must show exactly one draft for the tag. None is waited for. A draft that this run
  deleted a moment before and that is still listed is left out. Two other drafts (a second run,
  a draft made by hand) and a published release for the tag are not lag: the run stops at once;
  with two drafts nothing is public, and re-running the failed jobs deletes every draft of the tag first.
  The release is made public only once the list shows that one draft.
- The publish step itself is sent once and never repeated. After it, the release read by its tag
  must be the same release, no longer a draft, with its four files. A not-found or a still-a-draft
  answer is waited for. A different release id under the tag is not lag: the run stops at once, and the message says
  whether the publish step's answer showed the release public.
- If the read by tag still fails after the tries, the run fails. When the answer of the publish step
  showed the release public, the message says the release is public and only its confirmation
  failed. When that answer could not be read as the release, it says the release may already be
  public. Either way, check the release page by hand.

The count and the pause can be set with the environment variables `RELEASE_READ_TRIES` (1 to 100)
and `RELEASE_READ_PAUSE` (0 to 60 seconds); the tests use them. On 0.5.1 the first attempt failed
at the list because it did not yet show the draft a moment after it was made, although the draft
existed; re-running the failed jobs deleted that draft, made a new one and published it.

### How to release

After the version in `Cargo.toml` (and `Cargo.lock`) is bumped and merged to `main`:

```sh
git switch main && git pull --ff-only
git tag -a v0.4.1 -m "gitMedussa 0.4.1" && git push origin v0.4.1
```

Push the one tag by name, never with `git push --tags`: GitHub creates no push event when more
than three tags are pushed at once, so the release would silently not start. Then follow the run
under Actions, Release (`gh run list --workflow release.yml`). Without a cargo cache the run
takes about 10 minutes: the three installer jobs run side by side, each 7 to 9 minutes on the
last three releases.

### Recovery

| Where it failed | What is left | What to do |
|---|---|---|
| `check`: tag form or version | nothing | Delete the tag (`git push origin :refs/tags/v<version>`, `git tag -d v<version>`), fix the version on main through a pull request, tag again. If anyone may have fetched the tag, bump the version instead of reusing the name. |
| `check`: not on main | nothing | Delete the tag, merge to main first, tag a commit of main (on its first-parent line). If anyone may have fetched the tag, bump the version instead. |
| `check`: the tag names another commit | nothing | The tag was moved while the run waited; the run of the newer tag push is the one that counts. |
| `build`: an installer or smoke test | nothing | A runner problem: re-run the failed jobs. A real fault: delete the tag, fix through a pull request, tag again; if anyone may have fetched the tag, bump the version instead. |
| `publish`, before the draft is made public | at most a draft | Re-run the failed jobs: every draft of the tag is deleted and made again. (The read-back of the draft retries for about 27 seconds before it fails; on 0.5.1 a single read failed although the draft existed, and a re-run published it.) If the same step fails again, it is not a passing fault: either check the draft by hand (four files, title, notes) and publish it on the release page, or fix through a pull request and release a bumped version. |
| `publish`, two drafts of the tag after the draft was made | at most two drafts | Nothing is public; the run stops at once. Re-run the failed jobs: every draft of the tag is deleted and made again. |
| `publish`, a published release already exists | the published release | Nothing is changed. Releasing the same version again is a decision for the maintainer: delete that release by hand first, or bump the version. |
| `publish`, after the release was made public (the final read-back, retried for about 27 seconds) | the published release | The message says the release is public (or may already be, when the publish step's answer could not be read). Check the release page by hand. A re-run stops at "already published" and changes nothing. |

Use "Re-run failed jobs", not "Re-run all jobs": a full re-run uploads the installer artifacts
again under the same names, which has not been tried. Do not delete the tag of a published
release. A deleted tag should not be pushed again on a different commit if anyone may have
fetched it; bump the version instead.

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
Control-click, Open route of older macOS versions is not described there; the author could not verify that
Apple removed it in macOS Sequoia. Advanced alternative, not from
Apple's page: `xattr -dr com.apple.quarantine /Applications/gitMedussa.app`. The author could not test any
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
