# gitMedussa

gitMedussa is a cross-platform desktop Git client for Windows and macOS, inspired by the early,
free versions of GitKraken: a visual commit graph across many branches, who committed what,
right-click actions on commits and branches, diff, blame and history.

## Project priorities

In order:

1. **Efficiency and speed.** Very low memory use, lightning-fast start and interaction, careful
   memory and thread management. This outranks everything below.
2. **A beautiful interface.** The look and feel is a core feature, not a finish.
3. **One codebase for Windows and macOS**, released for both with minimum effort, as long as it
   does not cost efficiency or speed.

**Performance target.** The application must stay lightning fast on large repositories: roughly
100,000 commits and hundreds of branches. Performance is designed for and tested against that
scale. At the end of each iteration the main agent runs the benchmark on the maintainer's Mac and
records the figures; the gates and the three-attempt rule are in
[docs/roadmap.md](docs/roadmap.md).

**Technology.** Decided so far: a Rust core; the Git installed on the machine does the Git work,
none is bundled; unsigned releases for Apple Silicon Macs and for Windows on x64 and ARM64;
screen-reader accessibility is not a goal. The UI is built with GPUI. From iteration 2, reads go
through a long-lived `git` process; iteration 1 reads the history with one streaming `git` run per
load. `spikes/` is frozen reference code: it may be read, but is not copied into the product. The
full record is in [docs/architecture/decisions.md](docs/architecture/decisions.md).
Subagents writing GPUI code are pointed to the project skills in `.claude/skills/gpui-rules` and
`.claude/skills/gpui-test`.

## Versions

The product carries versions from now on. Iteration 4 is version 0.4.0 and its fix round is 0.4.1;
iteration 5 is version 0.5.0 (decided 2026-12-11) and its fix round is 0.5.1 (decided 2026-12-12);
iteration 6 is version 0.6.0 and its fix round is 0.6.1 (decided 2026-12-16); the second round on
iteration 6 is version 0.6.2 (decided 2026-12-29); the second further feature
iteration is 0.7.0 (decided 2026-12-15); its fix round is 0.7.1 (decided 2027-01-01);
milestone 1 will be version 1.0.0. Looking
back, iteration 3 was 0.3.0 and its fix round 0.3.1; nothing in the past is changed or re-tagged
for them. The examples give a pattern, `0.<iteration>.0` for an iteration and `0.<iteration>.<n>` for its fix rounds, and `1.0.0`
at milestone 1; the pattern is a reading of them, not a separate decision. Versions after 1.0.0 are
not decided.

The version lives in one place: the workspace version in `Cargo.toml`. The installers' file names
follow it, and the application shows it as "Version 0.4.1 (e7dfba7)": the version and the short
commit of the build. How a release is made is in
[docs/architecture/decisions.md](docs/architecture/decisions.md) and the
[roadmap](docs/roadmap.md).

## Working method

This repository is also a showcase of how its maintainer does agentic coding. These rules apply to
every Claude Code session here.

- **Interview first.** Before planning an increment or starting a long stretch of work, interview
  the maintainer in as many rounds as needed and confirm every major decision (features,
  architecture, framework, security, testing, docs).
- **The interview uses the question dialog.** Each round asks up to four questions through the
  question dialog. Every question gives the recommended option first, marked as recommended, then
  the other realistic options, and always allows a free-text answer. Rounds continue until nothing
  is left unclear or assumed. No skill or shorthand request (for example "grill me") changes this
  format.
- **Only the maintainer answers.** A decision put to the maintainer stays open until the
  maintainer answers it. The main agent, subagents and the advisor tool may look up facts and
  prepare the questions; they never answer a question for the maintainer, and their output is
  never presented as a decision.
- **Ask, do not assume.** When a request is unclear or a decision belongs to the maintainer, ask
  before acting.
- **Explain, then wait.** Before each iteration, explain its work packages: what each is for, how
  it will be built, and which model and effort its subagent gets. Then wait for questions. A
  question about starting is not a go: start only on an explicit go. One go covers one whole
  iteration as explained, and nothing beyond it.
- **The main agent orchestrates, subagents do the work.** The main agent plans, briefs, reviews and
  reports, and may read the repository and the pull request state to do so. Every change is made
  by subagents, small jobs included, launched in parallel when the work is independent.
- **Fit the subagent to the task.** Choose each subagent's model and reasoning effort from the
  complexity and length of its task: a small model at low effort for mechanical changes, Opus for
  sensitive code (credentials, SSH keys, tokens, and destructive Git operations such as hard
  reset, force push and discard), written tests first and reviewed by a second, independent
  subagent.
- **Iterations run on an iteration branch.** Each iteration has its own branch,
  `iteration/<n>-<name>`, cut from main. Subagents work in parallel on small branches, each in its
  own worktree. Reviewed work is merged into the iteration branch by a subagent. The finished
  iteration reaches main through one pull request.
- **Every piece of work is reviewed independently.** A second subagent that did not write the work
  reviews it before it is merged into the iteration branch. Sensitive code keeps the stricter rule
  above.
- **Park and continue.** During an iteration, do not block on a question while other work can go
  on: take the conservative choice or leave that piece, and list every open question and assumption
  in the end-of-iteration report. Stop only for something risky or irreversible, or when nothing
  else can move.
- **Never commit to main.** Every change, documentation included, is made on a branch and reaches
  main only through a pull request that the maintainer merges. Merging reviewed work into an
  iteration branch is the only merge Claude performs.
- **The maintainer releases.** Never merge into main, tag, publish, or start the next iteration
  without an explicit instruction, including when the maintainer is away. The pull request that
  ends an iteration is the only one opened without asking. A release is made by pushing the
  version tag (see Versions). A subagent pushes it only on the maintainer's explicit word for that
  version, each time, after the maintainer has merged the pull request (for example
  when the maintainer says to release 0.4.1). Never without that instruction.
- **Published screenshots hide the start of the path.** In any screenshot of the application that is
  committed or published (the README, the documents), the beginning of the file path shown in the
  status bar is redacted with a black box or a blur, so that the path is readable only from the
  repository's folder onwards and never shows a home folder or a user name. Whoever takes the
  screenshot applies this, and whoever reviews it checks it before the image is committed. This
  rule gives no permission to capture the screen: that still needs the maintainer's explicit
  permission each time.

## Models

- **Opus is the highest model for subagents.** Every subagent launch names its model explicitly
  (Haiku, Sonnet or Opus); none is left to inherit the main agent's model, and forks of the main
  agent are not used for work.
- **Model and effort are always visible.** Every subagent launch also sets its reasoning effort
  explicitly, and its description starts with both, for example `[opus·high] Build the diff
  view`, so the maintainer can see what each subagent runs on as well as what it is doing.
- **Commits name the model that made them.** Each commit's `Co-Authored-By` line names the model of
  the subagent that actually made it, for example `Co-Authored-By: Claude Haiku 5.5
  <noreply@anthropic.com>`, not the main agent's model.
- **Fable is the project advisor.** It runs the main session: it interviews, plans, briefs,
  reviews and reports. It does not implement.

## Methodology

- **Test-driven development.** Every behaviour change starts with a failing test, then the
  smallest change that makes it pass, then a refactor with the tests green. No production code
  without a test that needed it.
- **Probes and spikes are one exception.** In throwaway code under `spikes/`, shared core
  code is still test-driven, each probe has one interface behaviour written test-first, and the
  rest may be untested. Any exception beyond these two needs the maintainer's explicit approval,
  asked for beforehand.
- **Approved standing exception for code the test platform cannot observe (2026-12-04).** Code
  that GPUI's test platform cannot observe may be written without a test: pixel painting, window
  size and placement, the program entry point, and quit behaviour. Everything else stays
  test-first. Each end-of-iteration report lists exactly which code used this exception.

## Process order

1. Research the early versions of GitKraken (features, UX, UI).
2. Design round: agree the features, look and feel, and UX with the maintainer.
3. Architecture and framework decisions.
4. Roadmap and the content of the first iterations.

Steps 1 to 3 are done. The roadmap is [docs/roadmap.md](docs/roadmap.md).
