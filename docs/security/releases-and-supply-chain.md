# Releases and supply chain

This page explains how a gitMedussa release is built and published, what "unsigned" means for you,
how to check a download, and what in the build is pinned and what is not. It is for users who want
to know what they are trusting, and for reviewers.

Statements are read from the workflow files, scripts and repository settings as of version 0.5.1
(`main` at `45fa4897`, GitHub settings read on 2026-12-13). Where something was not checked, the
page says so.

## How a release is made

A release starts when the maintainer pushes a version tag, for example `v0.5.1`, on a commit of
`main`. Everything after that runs on GitHub-hosted machines in the
[Release workflow](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/release.yml).
The steps are in
[`packaging/release/release.sh`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/release/release.sh),
which has its own test script,
[`packaging/release/test-release.sh`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/release/test-release.sh),
run by CI.

```mermaid
flowchart TD
    tag["Maintainer pushes a tag vX.Y.Z on a commit of main"]
    check["check job, read-only: tag form, tag equals the Cargo.toml version, tag names the checked-out commit, commit is on main's first-parent line"]
    build["build job: the Package workflow in release mode, no cargo cache"]
    mac["macOS runner xcode-27: cargo build --release --locked, app bundle, ad-hoc signature, dmg, smoke test"]
    winx["Windows x64 runner: cargo build --release --locked, Inno Setup installer, smoke test"]
    wina["Windows ARM64 runner: cargo build --release --locked, Inno Setup installer, smoke test"]
    art["Three installers stored as workflow artifacts"]
    pub["publish job, the only job that can write: download, check exactly three files, write SHA256SUMS"]
    draft["Delete earlier drafts of the tag, create a draft release with four files"]
    verify["Read the draft back: files, title, notes; check the tag still names the built commit"]
    live["Publish the draft, marked pre-release below 1.0.0, and read it back"]

    tag --> check --> build
    build --> mac --> art
    build --> winx --> art
    build --> wina --> art
    art --> pub --> draft --> verify --> live
```

Step by step:

1. **Check** (read-only). The tag must have the form `v<digits>.<digits>.<digits>`, equal `v` plus
   the version in `Cargo.toml`, and be 0.4.1 or later. The tag on GitHub must name the commit that
   was checked out, and that commit must be on `main`'s first-parent line, so a commit of an
   unmerged branch cannot be released.
2. **Build.** The release calls the
   [Package workflow](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/package.yml)
   for three targets. Each build runs `cargo build --release --locked` from the tagged commit,
   checks that the checked-out commit is the run's commit, and uses no cache written by another
   run. The Mac build wraps the program in `gitMedussa.app`, gives it an ad-hoc signature and makes
   a `.dmg` ([`build-dmg.sh`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/macos/build-dmg.sh));
   the Windows builds make an Inno Setup installer
   ([`gitmedussa.iss`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/windows/gitmedussa.iss)).
   A smoke test on each runner checks the result: the Mac disk image is mounted, its structure,
   signature and version are checked and the program in it is started; each Windows installer is
   installed silently, the program is started, and it is uninstalled again.
3. **Publish.** The `publish` job is the only job with a token that can write to the repository
   (`contents: write`). It downloads the three installers, checks that they are exactly the three
   expected files and not empty, and computes `SHA256SUMS` from them. It refuses to touch a
   release that is already published. It deletes any draft for the tag, creates a new draft from
   the existing tag (it never creates a tag), reads the draft back, checks the tag still names the
   built commit, and only then publishes it.

The files of a release are named after the version:

| File | For |
| --- | --- |
| `gitmedussa-<version>-macos-arm64.dmg` | macOS on Apple Silicon |
| `gitmedussa-<version>-windows-x64-setup.exe` | Windows on x64 |
| `gitmedussa-<version>-windows-arm64-setup.exe` | Windows on ARM64 |
| `SHA256SUMS` | The SHA-256 checksums of the three installers |

Releases below 1.0.0 are marked as pre-releases on GitHub. They are on the
[Releases page](https://github.com/davidbejar/gitmedussa/releases).

**When the publish step fails.** A failure before the draft is made public leaves at most a draft,
which only people with write access can see. The documented recovery is to re-run the failed jobs
(every draft of the tag is deleted and made again) or, if the same step fails again, to check the
draft by hand and publish it on the release page. The full table of failures and what to do is in
[Packaging and releases](../development/packaging.md).

### Who can start a release

Anyone who can push a tag to the repository can start the Release workflow. On 2026-12-13 the
repository had one collaborator, the maintainer, with the admin role. What the files and settings
show beyond that:

- `main` has no branch protection rule. One repository ruleset exists (deletion and non-fast-forward
  rules), with enforcement switched **off**.
- No ruleset covers tags, immutable releases are switched off (GitHub API), and no required review
  was found. (An earlier roadmap entry mentions a tag ruleset, immutable releases and pinned
  actions; no file or setting read for this page shows them.)
- The workflows run with `contents: read` by default; only the `publish` job can write.
- `release.sh` reads tags and `main` from GitHub without a token, which works only while the
  repository is public.

So the protection of a release rests on the maintainer's GitHub account and on the checks in the
workflow, not on GitHub rules.

## Unsigned installers: what it means for you

gitMedussa's installers are not signed with a publisher certificate. This was decided at the start
of the project (see the [architecture decisions](../architecture/decisions.md)); signing can be
added later without changing the application.

**On macOS.** The app has an ad-hoc signature only (`codesign --sign -`): enough for Apple Silicon
to run it, but it carries no identity and is not notarised by Apple. macOS refuses to open it the
first time. You allow it in System Settings, Privacy & Security, with **Open Anyway**. The steps,
and what is and is not verified about them, are in [Install](../guide/install.md) and
[Packaging and releases](../development/packaging.md).

**On Windows.** The program and its installer are unsigned. SmartScreen may warn that the file is
not commonly downloaded; Smart App Control, when it is on, blocks unsigned installers. The
installer needs no administrator rights and installs for your user only.

**What you are trusting.** Without a signature, neither system can tell you who made the file or
whether it is the file the maintainer published. You trust:

- that the file you downloaded is the one on the project's Releases page (use `SHA256SUMS`, below);
- that the Releases page shows what the workflow built from the tagged source, which rests on the
  maintainer's GitHub account and the workflow;
- that the source, its dependencies, the GitHub Actions and the GitHub-hosted machines used by the
  build were not tampered with (see the tables below).

**There is no update mechanism.** gitMedussa never checks for or downloads updates. You get a new
version by downloading it yourself, so the same checks apply each time.

## Checking a download with `SHA256SUMS`

Each release has a file `SHA256SUMS` with one line per installer: the SHA-256 checksum and the file
name. To check a file, compute its checksum and compare it with the line for that file.

On macOS, in Terminal, in the folder of the download:

```sh
shasum -a 256 gitmedussa-0.5.1-macos-arm64.dmg
```

On Windows, in PowerShell:

```powershell
Get-FileHash .\gitmedussa-0.5.1-windows-x64-setup.exe -Algorithm SHA256
```

The two values must be the same (PowerShell prints it in capitals; the letters are the same).

**What this check can and cannot tell you.** `SHA256SUMS` is made by the same workflow run that
publishes the installers, and it is published in the same place. It is not signed.

- It **does** detect a download that was damaged, and a file from another source (a mirror, a copy
  someone sent you) that differs from the one on the Releases page, as long as you take
  `SHA256SUMS` from the Releases page itself.
- It **does not** detect a release that was changed at the source. Anyone able to replace an
  installer on the Releases page could replace `SHA256SUMS` too, and a build that was tampered with
  before the checksums were computed produces matching checksums.

## What is pinned and what is not

"Pinned" means fixed to an exact version or content, so that a later change elsewhere does not
change the build.

| Part | How it is fixed | Pinned? |
| --- | --- | --- |
| Rust crates | [`Cargo.lock`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.lock) is committed and every build uses `--locked` | Yes, by version and checksum for crates from crates.io, by commit for those from Git |
| GPUI and the other Zed crates | A Git dependency on one commit of the Zed repository, `0b8d056a5f11bb26f25ab3370523102612b20d84` ([`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml)) | Yes, by commit |
| Patched crates `async-task` and `calloop` | `[patch.crates-io]` entries from Git, each on one commit (`Cargo.toml`) | Yes, by commit |
| Rust toolchain | `RUST_TOOLCHAIN: "1.100.1"` in the workflow files, installed with `rustup`; there is no `rust-toolchain.toml` (the workflow comment explains why) | By version. How `rustup` verifies the download was not examined |
| Windows C runtime | Linked statically ([`.cargo/config.toml`](https://github.com/davidbejar/gitmedussa/blob/main/.cargo/config.toml)); CI checks the program imports no Visual C++ runtime | Part of the build, not a separate download |
| Build machines | GitHub-hosted images `xcode-27`, `windows-latest`, `windows-11-arm`, `ubuntu-latest` | No: images change when GitHub updates them |
| Inno Setup, `hdiutil`, `codesign` | Taken from the runner image | No |
| Documentation tools (MkDocs and its plugins) | `docs/requirements.lock.txt`, exact versions (arrives on `main` with the documentation pull request) | By version, without hashes |

GitHub Actions, per workflow:

| Workflow | Role | Actions | Pinned by |
| --- | --- | --- | --- |
| `release.yml`, job `check` | Checks the tag | `actions/checkout@v4` | Tag |
| `release.yml`, job `publish` | Publishes, the only job that can write | `actions/checkout@11d5960…` (v4.4.0), `actions/download-artifact@d3f86a1…` (v4.3.0) | Commit |
| `package.yml` (called by the release) | Builds the three installers | `actions/checkout@v4` (twice), `Swatinem/rust-cache@v2` (skipped in a release build), `actions/upload-artifact@v4` | Tag |
| `ci.yml` | Tests on pull requests and iteration branches | `actions/checkout@v4` (twice), `Swatinem/rust-cache@v2`, `actions/upload-artifact@v4`; also `pip install pefile` with no version | Tag |
| `docs.yml`, `pages.yml` (arrive on `main` with the documentation pull request) | Check and publish this site | `actions/checkout`, `actions/configure-pages`, `actions/upload-pages-artifact`, `actions/deploy-pages` | Commit |
| `spike-*.yml`, `watch-probe.yml` | Old probes, not part of a release | `actions/checkout@v4`, `actions/upload-artifact@v4` | Tag |

The point to note: the job that **builds** the installers uses actions by tag. A tag can be moved
by the action's owner, so a changed action would run inside the release build. Only the job that
**publishes** pins its actions by commit.

## Code scanning and dependency review

| What | State on 2026-12-13 | Source |
| --- | --- | --- |
| CodeQL code scanning | GitHub's default setup, configured on 2026-12-10, for the languages `actions`, `python` and `rust`, default query suite, on a weekly schedule (as the API reports it) | GitHub API |
| CodeQL alerts | The alerts API returned no alerts, in any state. The [roadmap](../project/roadmap.md) records three high alerts on `package.yml`, raised on the 0.4.1 pull request and fixed then. The two could not be reconciled (the alerts may have belonged to the pull request only). So this page does not say that scanning found nothing | GitHub API, roadmap |
| Secret scanning | On, with push protection | GitHub API |
| Dependabot | Vulnerability alerts on (none listed); security updates on. There is no `dependabot.yml`, so no routine version updates. Whether Dependabot matches the crates that come from Git commits (GPUI and its Zed crates) was not checked | GitHub API, repository files |
| Rust dependency audit tools | None: no `cargo-audit`, `cargo-deny` or `cargo-vet` in any workflow | Workflow files |
| Workflow checkout test | [`tools/test_workflows.py`](https://github.com/davidbejar/gitmedussa/blob/main/tools/test_workflows.py), run by CI, fails if a workflow that can be started by hand (or one it calls) checks out a commit named by an input; it also checks the release build's commit checks and that it skips the cache | Repository file |

Dependency changes follow the project's rules for every change: they are made on a branch,
reviewed by an independent agent and reach `main` through a pull request that the maintainer
merges. A move of the GPUI pin is a recorded maintainer
decision (see the [architecture decisions](../architecture/decisions.md)). No tool checks the
dependencies for known vulnerabilities in CI.

## Can you rebuild it and compare?

**Not established.** Nobody has rebuilt a release and compared it with the published files, and
the project makes no claim that its builds are reproducible. What is known:

- The source of a release is the tagged commit, and `Cargo.lock` fixes the Rust dependencies.
- The build embeds the commit it was built from (`GITMEDUSSA_COMMIT`, read by
  [`build.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/build.rs)), so
  a rebuild must set it to the same value.
- The build does not use the options commonly used to make Rust builds independent of the build
  machine's folders (for example `--remap-path-prefix`), and the runner images, Inno Setup and the
  disk-image tools are not pinned.

You can build from source yourself (see [Build](../development/build.md)); you then trust your own
build instead of the published one.

## Options that would raise assurance

None of these is decided. They are listed for the maintainer to weigh; each has a cost.

- **Sign and notarise the Mac app** with a Developer ID, and **sign the Windows program and
  installer** with a code-signing certificate. Needs paid developer accounts and secrets in CI. The
  steps are sketched in [Packaging and releases](../development/packaging.md).
- **Pin every action by commit**, starting with the installer build in `package.yml` and the
  `check` job of `release.yml`.
- **Build provenance attestations** (GitHub's artifact attestations), so a user can check which
  workflow run built a file.
- **Sign `SHA256SUMS`**, or publish it somewhere other than next to the files.
- **Protect tags and `main`** with enforced rulesets, and consider immutable releases.
- **A dependency audit in CI** (`cargo-audit` or `cargo-deny`), and Dependabot version updates.
- **Hashes for the documentation tools** in `docs/requirements.lock.txt` (`pip install
  --require-hashes`), and a pinned `pefile` in CI.
- **Pin the Rust toolchain** with a `rust-toolchain.toml` for the product, or verify it by hash.
- **Reproducible builds**: remap build paths and record the build environment, so that a rebuild
  can be compared.
