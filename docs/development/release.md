# Making a release

How a gitMedussa release is made and what the release workflow builds and checks. It is for the maintainer and for anyone who wants to know where a download comes from. The details of the installers and of every recovery step are in [packaging](packaging.md); this page is the summary.

## Versions

- The product's version lives in one place: `version` under `[workspace.package]` in the root `Cargo.toml`. The installers' file names, the version shown in the About card and the Windows file information all follow it.
- An iteration is `0.<iteration>.0` and its fix rounds are `0.<iteration>.<n>`: iteration 5 is 0.5.0 and its fix round 0.5.1. Milestone 1 will be 1.0.0. This pattern is a reading of the maintainer's examples; versions after 1.0.0 are not decided. Iterations 3 and 4 and their fix rounds were named 0.3.0, 0.3.1, 0.4.0 and 0.4.1; the tag `v0.4.0` exists but never had a release, and nothing earlier was re-tagged.
- The application shows "Version <version> (abc1234)": the version and the short commit of the build.
- Releases below 1.0.0 are published as pre-releases.

## How a release is made

A release is made only on the maintainer's explicit word for that version, after the maintainer has merged the pull request that ends the iteration or fix round into `main`. No agent releases on its own. Then:

1. The version in `Cargo.toml` (and `Cargo.lock`) is already the release's version, because it was set before the pull request.
2. From `main`, an annotated tag is made and that one tag is pushed by name:

   ```sh
   git switch main && git pull --ff-only
   git tag -a v<version> -m "gitMedussa <version>" && git push origin v<version>
   ```

   Never `git push --tags`: GitHub starts no workflow when more than three tags are pushed at once.
3. The push of a tag of the form `v<major>.<minor>.<patch>` starts the Release workflow (`.github/workflows/release.yml`). Follow it under Actions on GitHub, or with `gh run list --workflow release.yml`. It takes about 10 minutes: the three installer jobs run side by side, each 8 to 9 minutes on the last three releases.

Whether a version is out is shown only by the Releases page. A pushed tag does not mean a published release: if the publish job fails, the tag exists, the installers are built, and at most a draft remains, which only people with write access see.

## What the workflow does

The workflow has three jobs. The logic is in `packaging/release/release.sh`, which has its own tests (`packaging/release/test-release.sh`, run by CI).

| Job | What it does |
|---|---|
| `check` (read-only) | Checks that the tag is exactly `v` plus the version in `Cargo.toml` at the tagged commit, that the version is 0.4.1 or later, that the tag on GitHub names the commit that was checked out, and that the commit is on `main`'s own line (a commit of a work branch that was merged in cannot be released). |
| `build` | Calls the Package workflow with the release flag: the same three installers and smoke tests as on every pull request into `main`, built from the tagged commit, with no build cache so that a published installer never depends on a cache written by another run. |
| `publish` (the only job with a write token) | Checks that exactly the three installers are there and none is empty, writes `SHA256SUMS`, makes a draft release, reads the draft back, checks the tag still names the built commit, publishes it, and reads the published release back. A published release is never overwritten. |

A failure before the last step leaves at most a draft, which only people with write access see. [Packaging](packaging.md#recovery) has the table of what to do for each failure.

## What a release contains

| File | What it is |
|---|---|
| `gitmedussa-<version>-macos-arm64.dmg` | macOS on Apple Silicon, macOS 27 or later. |
| `gitmedussa-<version>-windows-x64-setup.exe` | Windows on x64. A per-user installer: no administrator rights. |
| `gitmedussa-<version>-windows-arm64-setup.exe` | Windows on ARM64. |
| `SHA256SUMS` | The SHA-256 checksum of each of the three files. |

The release notes say that gitMedussa uses the Git installed on the computer, explain that the installers are unsigned and how to open them, and carry GitHub's generated list of changes.

## Unsigned installers and checksums

All installers are **unsigned**: the macOS app has only an ad-hoc signature and is not notarised, and the Windows setups carry no certificate. macOS and Windows therefore warn when you open them, and Windows Smart App Control, when it is on, can block them. [Installing an unsigned build](packaging.md#installing-an-unsigned-build) says what to click. The decision so far is to release unsigned; [what would change with signing](packaging.md#what-changes-when-signing-is-added) is written down.

`SHA256SUMS` lets you check that the file you downloaded is the file the workflow published. Put it beside the installers and compare, for example `shasum -a 256 gitmedussa-<version>-macos-arm64.dmg` on a Mac against the line of the same name. Checksums show that a download is complete and unchanged; they are not a signature, and anyone who could replace an installer on the release page could replace the checksum file as well. The [security pages](../security/releases-and-supply-chain.md) describe what protects a release.
