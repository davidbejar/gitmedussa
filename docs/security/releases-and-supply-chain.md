# Releases and supply chain

This page explains how a gitMedussa release is built and published, what "unsigned" means for you,
how to check a download, and what in the build is fixed and what is not. It is for users who want
to know what they are trusting, and for reviewers.

!!! abstract "In short"
    **gitMedussa's installers are not signed.** On macOS you must approve the app by hand the first
    time ("Open Anyway"); on Windows SmartScreen may warn you, and Smart App Control, when it is
    on, blocks the installer. gitMedussa itself is a read-only viewer: it changes no repository,
    and its own code sends nothing over the network (its About window has a link that opens your
    browser, and one that opens the installed third-party notices file).

    **How a release is made.** It is built on GitHub's machines from a version tag by a workflow.
    What protects it is the maintainer's GitHub account and the checks in that workflow: no
    enforced branch or tag rules exist, and the job that builds the installers uses some GitHub
    Actions fixed only by a tag that their owner can move.

    **What the checksum file proves.** Each release has a `SHA256SUMS` file. Checking it catches a
    damaged download or a different copy from somewhere else. It cannot catch a release that was
    changed at its source, because the checksums are made by the same workflow, published in the
    same place, and not signed.

    **What is not known.** Nobody has rebuilt a release and compared it with the published files.
    How `rustup` checks the Rust toolchain it downloads was not examined.

    **Who checked this.** An AI agent wrote this page from the workflow files, scripts and the
    repository's GitHub settings. A second AI agent checked an earlier version against them on
    2026-12-13; the page was rewritten after that check. A third AI agent, which wrote none of it, re-checked the
    revised pages on 2026-12-13, and its corrections were applied; what it did not check, among them Windows, Git's source and release notes, Git 2.31.0, the shipped programs and the `unsafe` code, is listed in the [threat model's appendix](threat-model-evidence.md#how-this-model-was-made).
    No test was run for this page. No human security audit has taken place.

!!! tip "What you can do"
    - **Download only from the project's
      [Releases page](https://github.com/davidbejar/gitmedussa/releases),** and take `SHA256SUMS`
      from the same page.
    - **Check the download** against `SHA256SUMS`, as [below](#checking-a-download-with-sha256sums).
      A match shows that your file is the one on the Releases page. It does not show who built it,
      or that it was built from the published source.
    - **If the checksum differs, do not install the file.** Compare it with the Releases page
      again, and download it again from there.
    - **With Windows Smart App Control on,** the unsigned installer is blocked; see
      [Packaging and releases](../development/packaging.md#installing-an-unsigned-build).
    - **To trust your own build instead,** build gitMedussa from source
      ([Build](../development/build.md)).
    - **Repeat these checks for each new version.** gitMedussa never updates itself.

## How a release is made

A release starts when the maintainer pushes a version tag, for example `v0.5.1`, on a commit of
`main`. Everything after that runs on GitHub-hosted machines (runners) in the
[Release workflow](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/release.yml).
The steps are in
[`packaging/release/release.sh`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/release/release.sh),
which has its own test script,
[`packaging/release/test-release.sh`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/release/test-release.sh),
run by CI. [Making a release](../development/release.md) describes the same flow for the
maintainer.

```mermaid
flowchart TD
    tag["Tag pushed on main"]
    check["check: tag and commit"]
    build["build: three installers"]
    mac["macOS dmg, smoke test"]
    winx["Windows x64 setup, smoke test"]
    wina["Windows ARM64 setup, smoke test"]
    pub["publish: write SHA256SUMS"]
    draft["draft release, read back"]
    live["published, pre-release below 1.0.0"]

    tag --> check --> build
    build --> mac --> pub
    build --> winx --> pub
    build --> wina --> pub
    pub --> draft --> live
```

Step by step:

1. **Check** (read-only). The tag must have the form `v<digits>.<digits>.<digits>`, equal `v` plus
   the version in `Cargo.toml`, and be 0.4.1 or later. The tag on GitHub must name the commit that
   was checked out, and that commit must be on `main`'s first-parent line (the straight line of
   `main`'s own history, ignoring merged branches), so a commit of an unmerged branch cannot be
   released.
2. **Build.** The release calls the
   [Package workflow](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/package.yml)
   for three targets. Each build runs `cargo build --release --locked` from the tagged commit,
   checks that the checked-out commit is the run's commit, and uses no cache written by another
   run. It then makes the [third-party notices file](third-party-software.md) of its target, and
   stops if a crate in the program has no licence text; each installer puts the file beside the
   program. The Mac build wraps the program in `gitMedussa.app`, gives it an ad-hoc signature (a
   signature with no named publisher) and makes a `.dmg`
   ([`build-dmg.sh`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/macos/build-dmg.sh));
   the Windows builds make an installer with Inno Setup, a Windows installer maker
   ([`gitmedussa.iss`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/windows/gitmedussa.iss)).
   A smoke test (a quick check that the result starts) runs on each machine: the Mac disk image is
   mounted, its structure, signature and version are checked and the program in it is started;
   each Windows installer is installed silently, the program is started, and it is uninstalled
   again. The three installers are kept as workflow artifacts, GitHub's name for files a workflow
   stores for a later job.
3. **Publish.** The `publish` job is the only job of the release with a token that can change the
   repository (`contents: write`). It downloads the three installers, checks that they are exactly
   the three expected files and not empty, and computes `SHA256SUMS` from them. It refuses to touch
   a release that is already published. It deletes any draft for the tag, creates a new draft from
   the existing tag (it never creates a tag), reads the draft back (files, title, notes), checks
   the tag still names the built commit, and only then publishes it and reads it back.

The files of a release are named after the version:

| File | For |
| --- | --- |
| `gitmedussa-<version>-macos-arm64.dmg` | macOS on Apple Silicon |
| `gitmedussa-<version>-windows-x64-setup.exe` | Windows on x64 |
| `gitmedussa-<version>-windows-arm64-setup.exe` | Windows on ARM64 |
| `SHA256SUMS` | The SHA-256 checksums of the three installers |

Releases below 1.0.0 are marked as pre-releases on GitHub. They are on the
[Releases page](https://github.com/davidbejar/gitmedussa/releases).

**When the publish step fails.** If publishing fails before the release goes public, at most a
draft remains, visible only to people with write access. To recover, re-run the failed jobs, which
delete and recreate every draft of the tag. If the same step fails again, check the draft by hand
and publish it. This happened for 0.5.1: the publish step failed once, when reading back the
draft, and re-running the failed jobs published the release. The full table of failures and what
to do is in [Packaging and releases](../development/packaging.md).

### Who can start a release

Anyone who can push a tag to the repository can start the Release workflow. On 2026-12-13 the
repository had one collaborator, the maintainer, with the admin role. What the files and settings
show beyond that:

- `main` has no branch protection rule. One repository ruleset exists (a set of GitHub rules; this
  one would stop `main` being deleted or rewritten), but it is switched **off** and selects no
  branch.
- No ruleset covers tags. Immutable releases (GitHub's option that stops a release being changed
  after it is published) are switched off. No required review exists. (An earlier roadmap entry
  mentions a tag ruleset, immutable releases and pinned actions; no file or setting read for this
  page shows them.)
- Actions settings: any action may run, and pinning actions by commit is not required (repository
  setting, read on 2026-12-13).
- The workflows run with `contents: read` by default (the repository's default workflow
  permission is read, as the GitHub API reports it). Only the release's `publish` job can change
  the repository's contents (`contents: write`); the documentation site's `deploy` job, in
  `pages.yml`, can publish the site (`pages: write`, `id-token: write`).
- `release.sh` reads tags and `main` from GitHub without a token, which works only while the
  repository is public.

So the protection of a release rests on the maintainer's GitHub account and on the checks in the
workflow, not on GitHub rules.

## Unsigned installers: what it means for you

gitMedussa's installers are not signed with a publisher certificate. This was decided at the start
of the project ([ADR-0017](../decisions/adr/0017-publish-unsigned-builds.md), "Publish unsigned
builds", decided by the maintainer on 2026-11-30); signing can be
added later without changing gitMedussa.

**On macOS.** The app has an ad-hoc signature only (`codesign --sign -`): enough for Apple Silicon
to run it, but it carries no identity and is not notarised (scanned and approved by Apple). macOS
refuses to open it the first time. You allow it in System Settings, Privacy & Security, with
**Open Anyway**. The steps, and what is and is not verified about them, are in
[Install](../guide/install.md) and [Packaging and releases](../development/packaging.md). The app
is also signed without Apple's hardened runtime and without the App Sandbox, the two macOS
mechanisms that limit what other programs can do to a running app and what the app itself can
reach ([threat model](threat-model.md), T78).

**On Windows.** The program and its installer are unsigned. SmartScreen may warn that the file is
not commonly downloaded; Smart App Control (a Windows setting that blocks unsigned programs), when
it is on, blocks unsigned installers. The installer needs no administrator rights and installs for
your user only.

**What you are trusting.** Without a signature, neither system can tell you who made the file or
whether it is the file the maintainer published. You trust:

- that the file you downloaded is the one on the project's Releases page (use `SHA256SUMS`, below);
- that the Releases page shows what the workflow built from the tagged source, which rests on the
  maintainer's GitHub account and the workflow;
- that the source, its libraries, the GitHub Actions and the GitHub-hosted machines used by the
  build were not tampered with (see the tables below).

**There is no update mechanism.** gitMedussa never checks for or downloads updates. You get a new
version by downloading it yourself, so the same checks apply each time.

## Checking a download with `SHA256SUMS`

A checksum is a fingerprint of a file: any change to the file changes it. Each release has a file
`SHA256SUMS` with one line per installer: the SHA-256 checksum and the file name. To check a file,
compute its checksum and compare it with the line for that file; open `SHA256SUMS` in a text
editor to find the line. Use the name of the file you downloaded; the commands below show the
0.5.1 names as an example.

On macOS, in Terminal, in the folder of the download:

```sh
shasum -a 256 gitmedussa-0.5.1-macos-arm64.dmg
```

On Windows, in PowerShell:

```powershell
Get-FileHash .\gitmedussa-0.5.1-windows-x64-setup.exe -Algorithm SHA256
```

The two values must be the same (PowerShell prints it in capitals; the letters are the same). If
they differ, do not install the file; compare with the Releases page again and download the file
again from there.

**What this check can and cannot tell you.** `SHA256SUMS` is made by the same workflow run that
publishes the installers, and it is published in the same place. It is not signed.

- It **does** detect a download that was damaged, and a file from another source (a mirror, a copy
  someone sent you) that differs from the one on the Releases page, as long as you take
  `SHA256SUMS` from the Releases page itself.
- It **does not** detect a release that was changed at the source. Anyone able to replace an
  installer on the Releases page could replace `SHA256SUMS` too, and a build that was tampered with
  before the checksums were computed produces matching checksums.
- A matching checksum shows that your file is the one on the Releases page. It does not show who
  built it, or that it was built from the published source.

## What is pinned and what is not

"Pinned" means fixed to an exact version or content, so that a later change elsewhere cannot
silently change what is built. "Pinned by commit" means fixed to one exact commit, which cannot be
moved; "by tag" means fixed to a name that its owner can point at new code.

| Part | How it is fixed | Pinned? |
| --- | --- | --- |
| Rust libraries (crates) | [`Cargo.lock`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.lock) is committed and every build uses `--locked` | Yes, by version and checksum for crates from crates.io, by commit for those from Git |
| GPUI (the user-interface library) | A Git dependency on one commit of the `zed-industries/gpui` repository, `8033604e6b36262fd4548998ff5d0091d824ff37` ([`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml)) | Yes, by commit |
| `async-task` and `font-kit`, forks that GPUI depends on | Git dependencies of GPUI, each on one commit (`Cargo.lock`) | Yes, by commit |
| Rust toolchain | `RUST_TOOLCHAIN: "1.100.1"` in the workflow files, installed with `rustup`; there is no `rust-toolchain.toml` (the workflow comment explains why) | By version. How `rustup` verifies the download was not examined |
| Windows C runtime | Linked statically ([`.cargo/config.toml`](https://github.com/davidbejar/gitmedussa/blob/main/.cargo/config.toml)); CI checks the program imports no Visual C++ runtime | Part of the build, not a separate download |
| Build machines | GitHub-hosted images `xcode-27`, `windows-latest`, `windows-11-arm`, `ubuntu-latest` | No: images change when GitHub updates them |
| Inno Setup, `hdiutil`, `codesign` | Taken from the runner image | No |
| `cargo-deny`, the dependency checker (from 0.7.0) | `CARGO_DENY_VERSION: "0.20.2"` in `deny.yml`, built with `cargo install --locked` and kept in the workflow cache | By version. Not part of a release build. Its advisory list is fetched fresh at each run |
| Licence texts of crates that carry none | Copied into [`packaging/notices/`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/notices/supplement.json), one entry per crate version, with the address each was read from | Yes, committed |
| Documentation tools (MkDocs and its plugins) | `docs/requirements.lock.txt`, exact versions | By version, without hashes |

GitHub Actions, per workflow:

| Workflow | Role | Actions | Pinned by |
| --- | --- | --- | --- |
| `release.yml`, job `check` | Checks the tag | `actions/checkout@v4` | Tag |
| `release.yml`, job `publish` | Publishes; the only release job that can change the repository | `actions/checkout@11d5960…` (v4.4.0), `actions/download-artifact@d3f86a1…` (v4.3.0) | Commit |
| `package.yml`, jobs `gate` and `package` (called by the release) | Builds the three installers | `actions/checkout@v4` (twice), `Swatinem/rust-cache@v2` (skipped in a release build), `actions/upload-artifact@v4` | Tag |
| `ci.yml` | Tests on pull requests and iteration branches | `actions/checkout@v4` (twice), `Swatinem/rust-cache@v2`, `actions/upload-artifact@v4`; also `pip install pefile` with no version | Tag |
| `deny.yml` (from 0.7.0) | Checks the dependencies; not part of a release | `actions/checkout@11d5960…` (v4.4.0), `actions/cache@0057852…` (v4.3.0) | Commit |
| `docs.yml`, `pages.yml` | Check and publish this site; the `deploy` job can publish the site | `actions/checkout`, `actions/configure-pages`, `actions/upload-pages-artifact`, `actions/deploy-pages` | Commit |
| `spike-*.yml`, `watch-probe.yml` | Old probes, not part of a release | `actions/checkout@v4`, `actions/upload-artifact@v4` | Tag |

The point to note: the job that **builds** the installers uses actions by tag. A tag can be moved
by the action's owner, so a changed action would run inside the release build. Of the jobs that
make a release, only the job that **publishes** pins its actions by commit.

## Code scanning and dependency review

| What | State on 2026-12-13 | Source |
| --- | --- | --- |
| CodeQL code scanning (GitHub's tool that looks for security mistakes in the code) | GitHub's default setup, configured on 2026-12-10, for the languages `actions`, `python` and `rust`, default query suite, on a weekly schedule (as the API reports it) | GitHub API |
| CodeQL alerts | The alerts API returned no alerts, in any state, but the [roadmap](../project/roadmap.md) records three high alerts on `package.yml`, raised on the 0.4.1 pull request and fixed then. The two records disagree, and the alerts may have belonged to the pull request only. So this page does not claim that scanning found nothing | GitHub API, roadmap |
| Secret scanning (GitHub's check for passwords and tokens pushed by mistake) | On, with push protection | GitHub API |
| Dependabot (GitHub's service that reports libraries with known vulnerabilities) | Vulnerability alerts on (none listed); security updates on. There is no `dependabot.yml`, so no routine version updates. Whether Dependabot matches the crates that come from Git commits (GPUI and its Zed crates) was not checked | GitHub API, repository files |
| Rust dependency audit tools (tools that check the libraries against lists of known vulnerabilities) | On 2026-12-13: none. From version 0.7.0: `cargo deny`, as [below](#dependency-checks-from-070) | Workflow files |
| Workflow checkout test | [`tools/test_workflows.py`](https://github.com/davidbejar/gitmedussa/blob/main/tools/test_workflows.py), run by CI, fails if a workflow that can be started by hand (or one it calls) checks out a commit named by an input; it also checks the release build's commit checks and that it skips the cache | Repository file |

Dependency changes follow the project's rules for every change: they are made on a branch,
reviewed by an independent agent and reach `main` through a pull request that the maintainer
merges. From 2027-01-01 (the maintainer's decision), a fresh release of a dependency is taken only after a subagent has read
its diff and the review confirms it. The GPUI pin is a recorded maintainer decision
([ADR-0040](../decisions/adr/0040-pin-gpui-to-one-zed-commit.md), "Pin GPUI to one Zed commit"),
and so is its move
([ADR-0098](../decisions/adr/0098-move-the-gpui-pin-past-the-display-sleep-fix.md)).

### Dependency checks (from 0.7.0)

[`deny.yml`](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/deny.yml) runs
[`cargo deny`](https://embarkstudios.github.io/cargo-deny/) with
[`deny.toml`](https://github.com/davidbejar/gitmedussa/blob/main/deny.toml)
([ADR-0135](../decisions/adr/0135-check-licences-and-advisories-with-cargo-deny.md)).

| Check | What fails it |
| --- | --- |
| Advisories | A crate with a known vulnerability, or one reported unsound or unmaintained, in the [RustSec](https://rustsec.org/) list. A withdrawn (yanked) version only warns |
| Licences | A licence that is not on the list in `deny.toml`. GPL-3.0-only is allowed for gitMedussa's own crates only |
| Sources | A crate from anywhere but crates.io, GPUI's repository and the two forks GPUI depends on (`async-task` and `font-kit`); a Git dependency not fixed to a commit |
| Wildcards | A dependency with no version requirement |

It runs on pushes to iteration and work branches, on pull requests into `main`, by hand, and on
Mondays for advisories only, since an advisory can appear while nothing changes. GitHub runs a
schedule from the default branch only, and can switch it off in a public repository with no
activity for 60 days. No rule of the repository makes a red check stop a merge
([who can start a release](#who-can-start-a-release)): the maintainer sees it on the pull request.
A release does not run it again.

The checks cover the three released targets. `Cargo.lock` also lists crates for Linux and the web,
which no release compiles: on 2027-01-02 they held two advisories (RUSTSEC-2026-0192, `ttf-parser`
unmaintained, through GPUI's web platform; RUSTSEC-2026-0752, a deadlock in `zbus`, a Linux
library) and one licence that is not on the list (ISC, `libloading`). A build for Linux or the web
would have to deal with them first.

## Can you rebuild it and compare?

**Not established.** Nobody has rebuilt a release and compared it with the published files, and
the project makes no claim that its builds are reproducible. What is known:

- The source of a release is the tagged commit, and `Cargo.lock` fixes the Rust dependencies.
- The build embeds the commit it was built from (`GITMEDUSSA_COMMIT`, read by
  [`build.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/build.rs)), so
  a rebuild must set it to the same value.
- The build does not use the options commonly used to make Rust builds independent of the build
  machine's folders (for example `--remap-path-prefix`); without them the folder names of the
  build machine can end up in the program, so a rebuild elsewhere can differ. The runner images,
  Inno Setup and the disk-image tools are not pinned either.

You can build from source yourself (see [Build](../development/build.md)); you then trust your own
build instead of the published one.

## Known gaps

- **Unsigned installers.** Neither macOS nor Windows can tell you who made the file; on macOS the
  app also has no hardened runtime and no sandbox.
- **`SHA256SUMS` is not signed** and is published beside the installers, so it cannot reveal a
  release changed at its source.
- **One account.** No enforced branch or tag rule, no immutable releases and no required review:
  whoever controls the maintainer's GitHub account can publish a release.
- **Actions by tag in the installer build** and in the release's `check` job: a moved tag would
  run in the release build.
- **Unpinned tools.** Runner images, Inno Setup, the disk-image tools and `pefile` in CI are not
  pinned; the documentation tools are pinned by version without hashes; how `rustup` verifies the
  toolchain was not examined.
- **The dependency checks are narrow.** They know what the advisory list knows, they run from
  0.7.0 on, nothing forces a red check to stop a merge, and whether Dependabot reads the crates
  from Git commits was not checked.
- **Not reproducible as far as anyone knows.** No release has been rebuilt and compared.

## Options that would raise assurance

None of these was decided when this list was written. They are listed for the maintainer to weigh; each has a cost. Since then, on
2027-01-01, the maintainer decided that 0.7.0 adds a `cargo deny` job (advisories and licences) to CI, and a third-party notices file
to the installers ([Round 0.6.2](../project/iterations/round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer), question
17). Both are built for 0.7.0. Dependabot version updates are not decided.

- **Sign and notarise the Mac app** with a Developer ID, and **sign the Windows program and
  installer** with a code-signing certificate. Needs paid developer accounts and secrets in CI. The
  steps are sketched in [Packaging and releases](../development/packaging.md).
- **Pin every action by commit**, starting with the installer build in `package.yml` and the
  `check` job of `release.yml`.
- **Build provenance attestations** (GitHub's artifact attestations: a signed statement from
  GitHub saying which workflow run produced a file), so a user can check which run built a file.
- **Sign `SHA256SUMS`**, or publish it somewhere other than next to the files.
- **Protect tags and `main`** with enforced rulesets, and consider immutable releases. From
  GitHub's documentation, not verified here: an immutable release cannot have its files or tag
  changed after it is published, and a tag ruleset can stop a version tag being moved or deleted.
  Neither stops whoever controls the maintainer's account from publishing a new release or
  switching them off.
- **Dependabot version updates.**
- **Hashes for the documentation tools** in `docs/requirements.lock.txt` (`pip install
  --require-hashes`), and a pinned `pefile` in CI.
- **Pin the Rust toolchain** with a `rust-toolchain.toml` for the product, or verify it by hash.
- **Reproducible builds**: remap build paths and record the build environment, so that a rebuild
  can be compared.
