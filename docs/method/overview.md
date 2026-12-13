# How the project is built

In 14 days, one person and a set of AI agents produced 1,966 commits, 28 pull requests and 4,394 test attributes (functions marked as tests, counted by search, not a test run) in a Git client. This page says how, and how much of it you should trust. It is for a developer who is curious about agentic software development and has never seen this project. It is one of the two things the project wants to show; the other is the application itself. Everything here is taken from the repository: its rules, its history on GitHub and the reports of each iteration. The figures say how they were counted.

**The product.** gitMedussa is a desktop Git client for macOS and Windows, written in Rust. Today it is read-only: it shows a repository's history, diffs, file history and blame, and does not change the repository.

**The words used on this page.**

- The **maintainer** is the one human who owns the project.
- An **agent** is an AI model working in a coding session, with tools to read files, run commands and edit code. The project uses Claude models from Anthropic.
- The **main agent** is the long session that talks to the maintainer: it interviews, plans, writes briefs, reviews and reports. Its model is called Fable. It does not write code.
- A **subagent** is a short session that the main agent starts to do one job, with a written brief. Subagents write the code, tests and documents, review each other's work and merge it.
- **Haiku, Sonnet and Opus** are three Claude models that subagents run on. Haiku is used for mechanical jobs, Sonnet for most work, and Opus, the highest model the project uses for subagents, for sensitive code. [Roles and models](roles-and-models.md) gives the detail.
- A **brief** is the written instruction a subagent gets. It has no memory of earlier jobs.

## The idea

One person decides what the product is and what ships. AI agents do all the writing of code, tests and documents. Three things hold that arrangement together. First, the person is asked and decides: no agent answers a design question for them. Second, the work is cut into small pieces, and no piece is merged until a second agent, which did not write it, has reviewed it. Third, claims are checked by something other than the agent that made them: tests written before the code, a continuous-integration run on macOS and Windows, a benchmark with fixed limits, and reports that say plainly where the rules were not kept.

The rules are in the file `CLAUDE.md` at the root of the repository, which every agent session reads first. This page tells the story; [the working rules](rules.md), [roles and models](roles-and-models.md) and [reviews](reviews.md) give the detail.

## The loop

Every iteration, which is one whole feature, goes round the same loop.

```mermaid
flowchart TD
    A["Interview: the maintainer decides in rounds of questions"] --> B["Explain: the main agent describes each work package, with the model and effort of its subagent"]
    B --> C{"Explicit go from the maintainer?"}
    C -- "questions, no go yet" --> B
    C -- "go" --> D["Cut the iteration branch from main"]
    D --> E["Subagents build small packages in parallel, each on its own branch in its own worktree, test first"]
    E --> F["A second subagent reviews each package"]
    F -- "findings" --> E
    F -- "passes" --> G["A subagent merges it into the iteration branch"]
    G --> H{"More packages?"}
    H -- "yes" --> E
    H -- "no" --> I["Close-out: installers from CI, the benchmark against the three gates"]
    I -- "a gate missed, up to three attempts" --> E
    I --> J["One pull request with the report"]
    J --> K["The maintainer tries the build by hand and merges"]
    K --> L["On the maintainer's word, a version tag is pushed and CI publishes the release"]
```

In words:

1. **Interview.** Before anything is planned, the main agent interviews the maintainer, a few questions at a time, until nothing is assumed. Each question offers a recommended answer, other realistic options and always a free-text answer. Only the maintainer answers; an agent may look up facts and prepare the questions but never answers for them.
2. **Explain.** The main agent explains the iteration's work packages: what each is for, how it will be built and which model and effort its subagent gets. The maintainer asks questions. A question about starting is not a go.
3. **Go.** The maintainer says go. One go covers one whole iteration as explained, and nothing beyond it.
4. **Build in parallel.** The main agent cuts an iteration branch from `main`. Subagents work on small branches off it, each in its own git worktree, so two agents never share one checkout. [Parallel work](../development/parallel-work.md) says how.
5. **Test first.** Every behaviour change starts with a failing test, then the smallest change that makes it pass, then a refactor. The history shows it: 395 commits on `main` are titled `Red:` (a new failing test) and 229 `Green:` (the change that passes it). See [the rules](rules.md#test-first-and-its-approved-exceptions), which also says why these two numbers differ.
6. **Review.** A different subagent reviews each package before it is merged. Code that handles credentials, SSH keys, tokens or destructive Git operations gets the stricter rule: Opus writes it, tests first, and a separate reviewer checks it. See [reviews](reviews.md).
7. **Merge into the iteration branch.** A subagent merges reviewed work into the iteration branch. Nothing is merged into `main` at this stage.
8. **Park and continue.** While the maintainer is away the main agent keeps going. It does not stop to ask while other work can proceed: it takes the conservative choice, or leaves that piece, and lists the question in the report.
9. **Measure.** At the end the main agent runs the benchmark on the maintainer's Mac against three fixed gates. A missed gate means a retry, at most three attempts. See [Performance](../performance/overview.md).
10. **One pull request.** The maintainer gets one pull request from the iteration branch into `main`, with a report: what was built, what to try on each system, the benchmark, and every parked question with the choice taken.
11. **The maintainer merges and releases.** The maintainer merges, and starts the next iteration only by saying so. A release is made only on the maintainer's explicit word for that version: a subagent pushes the tag and CI checks it and publishes the installers ([making a release](../development/release.md)).

After an iteration comes a **fix round** when the maintainer has tried the build by hand and found things. It runs the same loop with a smaller plan.

## What it produced

All figures are for the `main` branch of the repository at commit `45fa4897`, the merge of version 0.5.1, counted on 2026-12-13.

| Figure | Value | How it was counted |
|---|---|---|
| Calendar span | 14 days, 2026-11-30 to 2026-12-13 | The date of the first commit, and of the merge of pull request 28 |
| Iterations | 6 feature iterations (0 to 5) and 4 fix rounds (after iterations 2, 3, 4 and 5) | The [list of iterations](../project/iterations/index.md) |
| Pull requests | 28, all merged; 10 of them are iterations or fix rounds | `gh pr list --state all` |
| Commits on `main` | 1,966 (1,667 ordinary, 299 merges) | `git rev-list --count origin/main`, with `--no-merges` and `--merges` |
| Commits by model | Sonnet 1,229, Opus 579, Haiku 74, Fable 7, none 77 | The `Co-Authored-By` trailer: `git log origin/main --format='%(trailers:key=Co-Authored-By,valueonly)'`. See [roles and models](roles-and-models.md#commits-name-the-model) |
| Rust code | 196,645 lines in `crates/`, comments and blank lines included, of which 76,349 are in `tests/` folders | All `.rs` files under `crates/` read together and their lines counted (`find`, `cat`, `wc -l`) |
| Tests | 4,394 Rust test functions (1,704 of them GPUI window tests) and 452 Python ones | The attributes `#[test]` and `#[gpui::test]` counted with `grep -rE` over `crates/`; the Python ones are the lines starting `def test_`. This counts functions, it is not a run. See [testing](../development/testing.md) |
| Busiest day | 301 commits on 2026-12-07 | Commit dates from `git log --format=%ad --date=short`, sorted and counted |

**How far to trust these figures.** Every commit has the maintainer's name as author, so Git alone cannot show who wrote what. The model named in `Co-Authored-By` is written by the agent that made the commit, so it is a statement, not a proof. The rule says the maintainer writes no code; the repository holds nothing that contradicts it, and nothing that proves it.

What these figures do not say: how many subagents were launched, how many tokens were spent in total, or what it cost in money. Those are not recorded in the repository as totals. Some pull request descriptions carry a table of subagents with tokens and durations, and two of them give a sense of scale: iteration 1 (pull request 17) lists about 5.0 million tokens over 30 lines of subagent work, and iteration 2 (pull request 18) totals 33 subagents, 5,258,482 tokens and 1,583 minutes of agent running time, 26 agents on Sonnet, 5 on Opus and 2 on Haiku. The pull requests of iteration 3, its fix round, iteration 5 and 0.5.1 carry no token figures. The main agent's own tokens are in none of these tables.

## What it costs, and where it is still rough

- **Review is a large part of the work.** In iteration 1 the lines of reviewers add up to about 2.0 million tokens against about 2.7 million for the authors (sums of the table in pull request 17). Independent review is the point, and it is not cheap.
- **The maintainer's time goes into decisions, not code.** Interviews, the explanation before each go, trying every build by hand and answering the parked questions are the maintainer's work. The method moves effort to that end; it does not remove it.
- **Agents cannot see the screen.** Tests on a headless platform cannot see pixels. The report of fix round 0.5.1 says it in bold: "Nothing of this round was seen on a screen". The maintainer tries builds by hand on the Mac, and in a Windows virtual machine when one is at hand; the reports list what was tried and what was not (nothing of fix round 0.5.1 had been seen on a screen when its report was written).
- **The rules are not always kept, and the reports say so.** Each outcome has a list of slips: tests written after the code, a statement by the main agent to the maintainer that was wrong, subagents cut off mid-task by a usage limit. [Reviews](reviews.md#what-goes-wrong-and-what-catches-it) quotes them. 49 commits on `main` that are not pull-request merges carry no model name, and 7 commits of the first day name Fable, the main agent's model, although that model is not meant to implement.
- **Not everything is measured on Windows.** The speed gates are measured on one Mac. CI builds and tests on Windows, but nothing of 0.5.1 has been tried on Windows beyond CI, except that the maintainer saw the dark title bar.
- **It is one project and one maintainer.** Nothing here shows that the method works for a team, a different language or a product with a different risk profile.

## Where to read next

- [The working rules](rules.md): the rules of `CLAUDE.md`, the branch model and the exceptions to test-first.
- [Roles and models](roles-and-models.md): who does what, and which model for which kind of work.
- [Reviews](reviews.md): how a piece of work is checked, and real cases where the checks caught something.
- [Parallel work](../development/parallel-work.md) and [agent tooling](../development/agent-tooling.md): the worktrees and the skills for agents.
- [The reports of each iteration](../project/iterations/index.md): the whole record.
