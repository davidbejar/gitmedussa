# Agent tooling

The files this repository keeps for its AI coding agents: the two skills for writing GPUI code, the language server, and how they are kept true. It is for anyone who wants to see how agents are prepared for this codebase; [how the project is built](../method/overview.md) says how they are used. A **skill** is a folder of instructions that an agent loads when a task matches it. **GPUI** is the user-interface library of the product, pinned to one commit of its own repository, `zed-industries/gpui` (until version 0.6.2, of Zed's). **`CLAUDE.md`** is the file of rules that every agent session in this repository reads first.

What the repository gives its coding subagents beyond `CLAUDE.md`, why, and how it is kept true.
Written for iteration 0, package e, on 2026-12-03. The parallel-work convention is a separate page:
[parallel-work.md](parallel-work.md).

## Why this exists

GPUI, the UI toolkit the product pins, has a short guide and little else: beyond it the source is the
documentation. Every subagent that touches the UI would otherwise rediscover the same traps (the
probe lost time to a key-binding panic, a lifetime error in listeners, a missing `flex_shrink`
argument; see `spikes/probe-gpui/NOTES.md`). Models also know older or different GPUI versions from
training. The tooling below puts knowledge that is correct for the exact pinned GPUI in front of the
subagent, and makes it checkable.

## What exists

| Tool | Where | What it is for | Who keeps it true |
|---|---|---|---|
| `gpui-test` skill | `.claude/skills/gpui-test/` | The GPUI team's own skill for `#[gpui::test]`: seeds, iterations, parking failures, reproducing flaky tests. Vendored unmodified. | Nobody edits `SKILL.md`; our corrections are in `PINNED-VERSION-NOTES.md` beside it |
| `gpui-rules` skill | `.claude/skills/gpui-rules/` | 122 rules for writing GPUI code in this product, each with a pointer to its proof and a per-rule evidence class, plus a test-first pattern, a source map and a verification log | The agent that changes the GPUI pin (below) |
| `check-citations.py` | `.claude/skills/gpui-rules/` | Re-checks every `path#symbol` citation in the rules against the pinned source, the product and the probe. 376 citations after the pin move of round 0.6.2 (2026-12-30), all passing. | Run it after any change to the rules or the pin |
| rust-analyzer plugin | maintainer's Claude Code install, not in the repository | Diagnostics and code navigation for `.rs` files | The maintainer (steps below) |
| Worktree convention | [parallel-work.md](parallel-work.md) | Several subagents at once without trampling each other | Already in place (package b) |

Not added on purpose: Rust workflow commands in `CLAUDE.md` (they belong in subagent briefs and CI;
decision of 2026-12-03, [ADR-0032](../decisions/adr/0032-give-agents-rust-analyzer-and-gpui-skills.md)).

## The two skills

### How Claude Code finds them

Read in Claude Code's documentation (code.claude.com/docs/en/skills, on 2026-12-03):

- A project skill is `.claude/skills/<skill-name>/SKILL.md`. Claude Code loads project skills from
  `.claude/skills/` in the directory where it starts and in every parent directory up to the
  repository root. "Commit it so your team gets it too."
- `SKILL.md` is YAML front matter between `---` markers, then Markdown. All fields are optional,
  `description` is recommended (Claude uses it to decide when to load the skill), `name` defaults to
  the directory name, and unknown fields are ignored without an error. Both of ours have `name` and
  `description`.
- A skill directory may hold more files (`reference.md`, `scripts/`); `SKILL.md` should link them
  and stay under 500 lines. `gpui-rules/SKILL.md` is about 900 lines after round 0.6.2 (well over that advice; if loading it costs too much, split the newest sections into `reference/`), with `reference/` and a script beside it.
- Subagents: the sub-agents documentation says a subagent's `skills:` field preloads skills into its
  context, and that without it "the subagent can still discover and invoke project, user, and plugin
  skills through the Skill tool". Built-in agents do not preload skills. Subagents inherit
  `CLAUDE.md` (except the built-in Explore, Plan and web-fetch agents).

Checked in this repository: `.claude/skills/` is not ignored. `git check-ignore -v` on both
`SKILL.md` files prints nothing (exit status 1) and there is no `core.excludesfile`; `.gitignore`
lists only `research_notes/`, `.DS_Store`, `Thumbs.db`, `spikes/*/target/`, `__pycache__/` and
`.worktrees/`. No `.claude/settings*.json` is part of this change.

**Not verified:** that a running Claude Code session actually lists the two skills. This work could
not restart a session. The paths and the format match the documentation exactly; the first session
started after this is merged should show `gpui-rules` and `gpui-test` under `/` (or in the skill
list). Also not verified: that a subagent given a general-purpose type actually calls the Skill tool
unprompted.

### What the orchestrator puts in a brief

Do not rely on discovery by description. For any package that touches GPUI, the brief says:

> Before writing GPUI code, load the project skill `gpui-rules` (`.claude/skills/gpui-rules/SKILL.md`)
> and follow its references; for tests also load `gpui-test` and read its `PINNED-VERSION-NOTES.md`.
> If the Skill tool does not list them, read those files directly. Cite the rule numbers you relied on.

A subagent definition for GPUI work can instead list both in its `skills:` front matter so that they
are injected at start.

### Keeping the skills in step with the GPUI pin

The pin is commit `8033604e6b36262fd4548998ff5d0091d824ff37` of `zed-industries/gpui` (git `rev` for
`gpui` and `gpui_platform`), since version 0.6.2, and both skills were checked against it on 2026-12-30;
until then it was commit `0b8d056a5f11bb26f25ab3370523102612b20d84` of the Zed repository. The first pin, `7ac54b354902618be46dccf90c06edffdf0b87dd`, was
taken from the iteration 0 brief and equals the probe's pin; package a's trial report recommends
options for the library question and the maintainer's decision of 2026-12-04 (build our own parts
on Zed's GPUI, keep this pin) is recorded in [ADR-0039](../decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md) and [ADR-0040](../decisions/adr/0040-pin-gpui-to-one-zed-commit.md), with the move of
2026-12-10 (past the macOS display-sleep fix) in [ADR-0098](../decisions/adr/0098-move-the-gpui-pin-past-the-display-sleep-fix.md). **If the product ends up on any other GPUI snapshot,
redo everything below before UI work starts.** When the pin changes:

1. Get the source of the new commit: any build of it puts it in cargo's git cache
   (`~/.cargo/git/checkouts/gpui-*/`), or clone the repository and check the commit out. Then update the
   `PIN` constant at the top of `.claude/skills/gpui-rules/check-citations.py` and the commit in
   `gpui-rules/SKILL.md` (T1), `gpui-test/NOTICE.md` and `gpui-test/PINNED-VERSION-NOTES.md`.
2. Run `python3 -I .claude/skills/gpui-rules/check-citations.py`. It finds the source in cargo's cache by
   the `PIN`; `--gpui DIR` names a clone instead, and `--repo DIR` another checkout of this repository
   (for rules about product code that is still on another branch). Every `MISSING` line is a rule
   whose proof moved or vanished: read the new source, fix or drop the rule. If GPUI renamed or split
   crates, correct the prefix table (`CRATES`) in the script and the citation key in `SKILL.md` too.
3. The script proves places, not claims. Re-read the rules that rest on behaviour that tends to
   change: S5 (window bounds), K2/K3 (key parsing), L2/L3 (uniform list signature), L9 (scroll
   limits), M2 to M4 (menus, drag), M8 (wheel), A2/A3 and A5 to A8 (spawn, timers, defer, frames), P3
   (`PathBuilder`), X3 to X6 (test context methods).
   `reference/verification-log.md` says which rules rest on reading only.
4. `gpui-test`: compare `.agents/skills/gpui-test/SKILL.md` at the new commit with the vendored copy
   (`diff`). If it changed, copy the new file unchanged, update `NOTICE.md` (commit, last-change
   commit) and re-check `PINNED-VERSION-NOTES.md` item by item. If the file moved or its licence
   marking changed, redo the licence reading in `NOTICE.md` first.
5. Run the probe-style test pattern once (`reference/testing-pattern.md`) against the new pin; a
   compile error in the recipes means a rule is stale. Recheck the interface tests' window context
   (`crates/gitmedussa/tests/common/visual.rs`) too, at every pin move: it reads GPUI's diagnostic `App::debug_state()` and leaks its
   context on purpose, which the maintainer accepted on that condition (2027-01-01).
6. Record the date and the new commit in the verification log.

## The vendored GPUI skill and its licence

`.agents/skills/gpui-test/SKILL.md` exists in the GPUI repository at the pinned commit and is copied
byte-for-byte. What the repository says about its licence at that commit (read on 2026-12-30):

- the root has one licence file, `LICENSE-APACHE`, and `README.md` says GPUI is licensed under Apache-2.0;
  the exceptions it names are the bundled fonts and two example pictures;
- no other licence file covers `.agents/`, there is no `NOTICE` file, and the skill has no header of its
  own, so its licence is read from the repository's statements.

So the copy is taken as Apache-2.0, with the licence text and the origin beside it
(`LICENSE-APACHE`, `NOTICE.md`). Until version 0.6.2 the copy came from the Zed repository, where the
default is GPL-3.0-or-later, and this page named that licence. Either licence allows the copy in this
GPL-3.0 project. `NOTICE.md` has the reasoning. The skill's own mistakes and its mismatches with our use are
in `PINNED-VERSION-NOTES.md`.

## The rust-analyzer plugin (a step for the maintainer)

This part was prepared by reading; **nothing here was run**, and nothing was installed.

### What was read

- `anthropics/claude-plugins-official` (default branch `main`, commit `e599fbc` of 2026-12-02),
  `.claude-plugin/marketplace.json`: the marketplace is named `claude-plugins-official`; it lists a
  plugin named `rust-analyzer-lsp` ("Rust language server for code intelligence and analysis",
  category `development`, source `./plugins/rust-analyzer-lsp`) with an LSP server whose `command` is
  the bare name `rust-analyzer` and which handles the extension `.rs`.
- `plugins/rust-analyzer-lsp/README.md` in that repository: the plugin does not contain the server;
  install it with `rustup component add rust-analyzer` (recommended), `brew install rust-analyzer`,
  a package manager, or a release download.
- Claude Code documentation, "Install and manage plugins" and "Add components to a plugin"
  (code.claude.com, read 2026-12-03): the install form is `/plugin install <name>@<marketplace>`; in
  a session it opens the plugin's details so you can review it and choose a scope; Claude Code adds
  the official marketplace by itself the first time an interactive terminal session starts; the
  plugin's server "starts `command` by name from the user's `PATH`. When the binary isn't there, the
  server fails to start and `claude --debug` logs `LSP server <name> failed to start`", and the
  plugin "doesn't install the server binary".

### What is true on this machine (read-only checks by this agent)

- `rustup component list --installed` for the default toolchain (`stable-aarch64-apple-darwin`)
  shows `cargo`, `clippy`, `rust-docs`, `rust-std` (macOS arm64, Windows x64, Windows ARM64),
  `rustc`, `rustfmt`. **`rust-analyzer` is not installed.** The toolchain's `bin/` has no
  `rust-analyzer`.
- `rustup` is at `/opt/homebrew/bin/rustup`. Its proxy folder `/opt/homebrew/opt/rustup/bin`
  contains a `rust-analyzer` proxy, but `~/.cargo/bin` does not exist and in this agent's shell
  `cargo` and `rustc` were not on `PATH`. Whether the maintainer's own shell, and the shell Claude
  Code starts the language server from, has the proxy folder on `PATH` is unknown; the plugin finds
  `rust-analyzer` only through `PATH`.

### Commands

1. Install the component for the default toolchain, in a terminal:

   ```sh
   rustup component add rust-analyzer
   rust-analyzer --version
   ```

   The second line must print a version. If it says "command not found", the folder with the rustup
   proxies is not on `PATH` for that shell (on this machine `/opt/homebrew/opt/rustup/bin`); fix the
   `PATH` or use `brew install rust-analyzer` instead, which puts the binary in `/opt/homebrew/bin`.
   If the project later pins a toolchain in a `rust-toolchain.toml`, that toolchain needs the
   component too.
2. In Claude Code, start a new interactive session and run:

   ```text
   /plugin install rust-analyzer-lsp@claude-plugins-official
   ```

   Review the details, then choose a scope. Choose **user**. **Project** scope would put an entry
   in `.claude/settings.json`, and **local** scope writes `.claude/settings.local.json` inside the
   checkout, which this repository's `.gitignore` does not list; no `.claude/settings*.json` belongs
   in this repository. The equivalent from a shell is `claude plugin install
   rust-analyzer-lsp@claude-plugins-official` (user scope by default).
3. Apply it with `/reload-plugins` if the summary asks for it, then check: `/plugin` shows it on the
   **Installed** tab, `claude plugin list` lists it, and the **Errors** tab is empty. If the server
   does not start, `claude --debug` logs `LSP server rust-analyzer failed to start`, which means step
   1's `PATH` problem.

### Not verified

- That the command works on this machine: not run. In particular the `PATH` question above.
- Whether `rust-analyzer` in a GPUI workspace is fast enough, and what it adds to memory or disk.
  It runs its own `cargo` checks, and cargo serialises on the build directory lock, so on a busy
  machine it can compete with the builds that [parallel-work.md](parallel-work.md) caps at two.
  Watch for this once the workspace exists.
- That subagents (as opposed to the main session) get the language server's diagnostics. The plugin
  documentation describes the plugin for Claude Code sessions; the author found nothing about subagents.
- That `cargo` itself is on the `PATH` of subagent shells: an agent in this repository found it was
  not, and used `$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin`. Subagent briefs that
  build must give that path or the maintainer must fix `PATH`.

The roadmap's two TO VERIFY rows for package e are resolved by this page: the skill may be vendored (its
licence is in the section above); the plugin command is as above, still unrun, and the
`rust-analyzer` rustup component is **not** currently installed.

## What was looked at and not adopted

Looked at on 2026-12-03, when GPUI was still part of the Zed repository; "at the pin" means the pin of then.

| Item | Why not |
|---|---|
| `AprilNEA/gpui-skills` | Looked at only its file listing on GitHub (a `gpui` and a `gpui-component` skill, each with `rules/`). The author did not read the rules, so none of their text informed ours. The GitHub API reports no licence for the repository and it has no licence file at its top level (the brief expected MIT; not confirmed), so nothing could be copied anyway. |
| `longbridge/gpui-component` agent files | Looked at only the names at its top level (`.agents`, `.claude`, `AGENTS.md`, `skills`) and its licence field (`NOASSERTION`; an `LICENSE-APACHE` file is present). Not read: the component library is out of scope for the product, and the brief said not to write rules about it. |
| Zed's other skills at the pin (`gpui-bench`, `lint-creator`, `zed-cherry-pick`) | `gpui-bench` is about Zed's Criterion benchmarks; revisit when the product benchmark (package f) needs GPUI frame measurements. `lint-creator` and `zed-cherry-pick` are about Zed's own repository. |
| Zed's `AGENTS.md` | Zed's Rust style rules and workflow, including an instruction to edit `README.md`; third-party text, read for the GPUI summary and the timer rule only. Cited, not copied. |
| Zed's `ui` and `editor` crates | They need Zed's theme and settings stack; the probe counted 39 Zed crates among the editor's 70 direct dependencies (`NOTES.md`). |
| GPUI's `crates/gpui_tokio` | Exists at the pin; not read and not needed (Git work goes through a long-lived `git` process). |
| Other language-server plugins in the official marketplace | Only `rust-analyzer-lsp` is for a language this project uses. Claude Code's page on the official code-intelligence plugins (`plugins/code-intelligence.md`) was not read; the plugin facts above come from the marketplace repository and two other documentation pages that agree. |
| Rust workflow commands in `CLAUDE.md` | Decided against on 2026-12-03: they belong in briefs and CI. |
| A Claude Code settings change or hook to load the skills | Not needed: project skills are discovered by path; no settings are changed. |
