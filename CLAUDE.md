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
scale.

**Technology.** Decided so far: a Rust core; the Git installed on the machine does the Git work,
none is bundled; unsigned releases for Apple Silicon Macs and for Windows on x64 and ARM64;
screen-reader accessibility is not a goal. The UI is built with GPUI. Reads go through a long-lived
`git` process. `spikes/` is frozen reference code: it may be read, but is not copied into the
product. The full record is in [docs/architecture/decisions.md](docs/architecture/decisions.md).

## Working method

This repository is also a showcase of how its maintainer does agentic coding. These rules apply to
every Claude Code session here.

- **Interview first.** Before planning an increment or starting a long stretch of work, interview
  the maintainer in as many rounds as needed and confirm every major decision (features,
  architecture, framework, security, testing, docs). Use the question dialog, several questions
  with options per round.
- **Ask, do not assume.** When a request is unclear or a decision belongs to the maintainer, ask
  before acting.
- **Explain, then wait.** Before each increment, explain its work packages: what each is for and
  how it will be built. Then wait for questions. A question about starting is not a go: start only
  on an explicit go, and that go covers only the packages just listed.
- **The main agent orchestrates, subagents do the work.** The main agent plans, briefs, reviews and
  reports, and may read the repository and the pull request state to do so. Every change is made
  by subagents, small jobs included, launched in parallel when the work is independent.
- **Fit the subagent to the task.** Choose each subagent's model and reasoning effort from the
  complexity and length of its task: a small model at low effort for mechanical changes, Opus for
  sensitive code (credentials, SSH keys, tokens, and destructive Git operations such as hard
  reset, force push and discard), written tests first and reviewed by a second, independent
  subagent.
- **Never commit to main.** Every change, documentation included, is made on a branch and reaches
  main only through a pull request that the maintainer merges. This is the only way to work here.
- **The maintainer releases.** Never merge, tag, publish or open the next pull request without an
  explicit instruction, including when the maintainer is away.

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
- **Probes and spikes are the one exception.** In throwaway code under `spikes/`, shared core
  code is still test-driven, each probe has one interface behaviour written test-first, and the
  rest may be untested. Any other exception to test-driven development needs the maintainer's
  explicit approval, asked for beforehand.

## Process order

1. Research the early versions of GitKraken (features, UX, UI).
2. Design round: agree the features, look and feel, and UX with the maintainer.
3. Architecture and framework decisions.
4. Roadmap and the content of the first iterations.
