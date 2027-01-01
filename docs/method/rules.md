# Working rules

The rules every agent session in this repository follows, how the branches are arranged, and the exceptions to test-first. It is for a developer who wants to know exactly what the method asks of the agents and of the maintainer. The rules live in `CLAUDE.md` at the root of the repository; where this page quotes them, the words are the file's words.

## Where the rules live and how they grew

`CLAUDE.md` is read by every Claude Code session that starts in this repository, the main one and every subagent. The rules were not all written at the start. The repository's first day added several as pull requests: the rule that nothing is committed to `main` (pull request 1), the labelling of subagents by model and effort (4) and the rule that commits name the model that made them (7). The rule on how the interview is held and who answers came on 2026-12-06 (21). The exception to test-first for code the test platform cannot observe was approved on 2026-12-04. Rules are changed by pull request like any other file, and the maintainer merges them.

## The rules

The section "Working method" of `CLAUDE.md` is the core. Each rule below is quoted, with a line on why it matters.

| Rule | In `CLAUDE.md` | Why it matters |
|---|---|---|
| **Interview first** | "Before planning an increment or starting a long stretch of work, interview the maintainer in as many rounds as needed and confirm every major decision (features, architecture, framework, security, testing, docs)." | Agents are fast at building and weak at knowing what the maintainer wants. Decisions are made up front, in writing, and the records of them are the [decision records](../decisions/index.md). |
| **The interview uses the question dialog** | "Each round asks up to four questions through the question dialog. Every question gives the recommended option first, marked as recommended, then the other realistic options, and always allows a free-text answer." | The maintainer can answer a round in a minute, and is never forced into a choice the agent invented. |
| **Only the maintainer answers** | "A decision put to the maintainer stays open until the maintainer answers it. The main agent, subagents and the advisor tool may look up facts and prepare the questions; they never answer a question for the maintainer, and their output is never presented as a decision." | Without this, a confident agent turns its own guess into a decision and nobody notices. |
| **Ask, do not assume** | "When a request is unclear or a decision belongs to the maintainer, ask before acting." | The cheap moment to correct a plan is before the work starts. |
| **Explain, then wait** | "Before each iteration, explain its work packages: what each is for, how it will be built, and which model and effort its subagent gets. Then wait for questions. A question about starting is not a go: start only on an explicit go. One go covers one whole iteration as explained, and nothing beyond it." | The maintainer approves a plan, not a hope. The scope of a go is fixed, so nothing grows quietly. |
| **The main agent orchestrates, subagents do the work** | "The main agent plans, briefs, reviews and reports, and may read the repository and the pull request state to do so. Every change is made by subagents, small jobs included, launched in parallel when the work is independent." | The main agent's attention stays on the whole, and the work runs in parallel. See [roles and models](roles-and-models.md). |
| **Fit the subagent to the task** | "Choose each subagent's model and reasoning effort from the complexity and length of its task: a small model at low effort for mechanical changes, Opus for sensitive code (credentials, SSH keys, tokens, and destructive Git operations such as hard reset, force push and discard), written tests first and reviewed by a second, independent subagent." | Money and care go where a mistake costs most. |
| **Iterations run on an iteration branch** | "Each iteration has its own branch, `iteration/<n>-<name>`, cut from main. Subagents work in parallel on small branches, each in its own worktree. Reviewed work is merged into the iteration branch by a subagent. The finished iteration reaches main through one pull request." | One pull request per iteration gives the maintainer one thing to read and to merge. |
| **Every piece of work is reviewed independently** | "A second subagent that did not write the work reviews it before it is merged into the iteration branch. Sensitive code keeps the stricter rule above." | See [reviews](reviews.md). |
| **Park and continue** | "During an iteration, do not block on a question while other work can go on: take the conservative choice or leave that piece, and list every open question and assumption in the end-of-iteration report. Stop only for something risky or irreversible, or when nothing else can move." | The maintainer does not have to be at the keyboard for work to progress, and nothing is decided in the dark: every parked choice is listed. |
| **Never commit to main** | "Every change, documentation included, is made on a branch and reaches main only through a pull request that the maintainer merges. Merging reviewed work into an iteration branch is the only merge Claude performs." | `main` only ever holds what the maintainer accepted. |
| **The maintainer releases** | "Never merge into main, tag, publish, or start the next iteration without an explicit instruction, including when the maintainer is away." | The irreversible acts, which are publishing and starting the next stretch, stay with the person. See [making a release](../development/release.md). |
| **Published screenshots hide the start of the path** | "In any screenshot of the application that is committed or published (the README, the documents), the beginning of the file path shown in the status bar is redacted with a black box or a blur, so that the path is readable only from the repository's folder onwards and never shows a home folder or a user name." | A public repository must not leak the maintainer's home folder. Whoever takes the screenshot applies the rule, and the reviewer checks it. |

Two rules about naming are also in the file. "Every subagent launch also sets its reasoning effort explicitly, and its description starts with both, for example `[opus·high] Build the diff view`, so the maintainer can see what each subagent runs on as well as what it is doing." And "Each commit's `Co-Authored-By` line names the model of the subagent that actually made it". More on both in [roles and models](roles-and-models.md).

## Test-first, and its approved exceptions

The section "Methodology" of `CLAUDE.md` says:

> **Test-driven development.** Every behaviour change starts with a failing test, then the smallest change that makes it pass, then a refactor with the tests green. No production code without a test that needed it.

Two exceptions are written down, and nothing else is allowed without the maintainer's approval, asked for beforehand.

- **Probes and spikes.** In throwaway code under `spikes/`, shared core code is still test-driven, each probe has one interface behaviour written test-first, and the rest may be untested.
- **The standing exception of 2026-12-04, for code the test platform cannot observe.** "Code that GPUI's test platform cannot observe may be written without a test: pixel painting, window size and placement, the program entry point, and quit behaviour. Everything else stays test-first. Each end-of-iteration report lists exactly which code used this exception." The reports do this: see the section "Code written under the standing exception" in the [report of fix round 0.5.1](../project/iterations/fix-round-0-5-1.md), for example.

How the rule shows up in the history: on `main`, 395 commit titles start with `Red:` (a failing test), 229 with `Green:` (the change that makes it pass) and 23 with `Refactor:`. Another 145 start with `Test:` or `Tests:` (105 and 40). All counted from `git log origin/main --format=%s`. Red outnumbers Green, and the repository does not say why. Three things in the record could account for part of it: a change that passes a Red commit may carry another title; one Green commit may answer several Reds; and the reports note that some Red commits fail by not compiling, because the new code does not exist yet. The count is a trace, not a proof: not every change has a separate Red commit, and the reports list the cases where tests came after the code. [How the tests are written and run](../development/testing.md) has the details of the test platform.

## Park and continue

An iteration can run for hours while the maintainer is away. The main agent does not wait for an answer if other work can go on. It picks the conservative choice, or leaves that piece, and writes the question and the assumption in the report that ends the iteration. Each outcome page ends in a list of such points. The [report of iteration 5](../project/iterations/iteration-5.md) has a long list of "Open points for the maintainer", and its text says that nothing in it was asked of the maintainer: "every point is a working choice of a package author, or a fact found on the way, and each can be changed."

The rule has a limit: the main agent stops for "something risky or irreversible, or when nothing else can move". A release, a merge into `main` and a destructive operation are never parked and continued; they wait for the maintainer.

## The branch model

```mermaid
flowchart LR
    M["main: only the maintainer's merge of a pull request"]
    I["iteration branch, for example iteration/5-history-blame"]
    W1["work branch it5/file-log, in its own worktree"]
    W2["work branch it5/blame, in its own worktree"]
    W3["work branch it5/file-menu, in its own worktree"]
    M -- "cut from main" --> I
    I -- "cut from the iteration branch" --> W1
    I -- "cut from the iteration branch" --> W2
    I -- "cut from the iteration branch" --> W3
    W1 -- "after an independent review, merged by a subagent" --> I
    W2 -- "after an independent review, merged by a subagent" --> I
    W3 -- "after an independent review, merged by a subagent" --> I
    I -- "one pull request, merged by the maintainer" --> M
    M -- "on the maintainer's word, a tag v0.5.0" --> R["GitHub release with three installers"]
```

- The names are real conventions: `iteration/<n>-<name>` for the iteration branch, `it<n>/<short-name>` for a work branch (`it<n>f/<short-name>` was used in fix rounds), and a worktree folder `.worktrees/<short-name>`. [Parallel work](../development/parallel-work.md) has the commands.
- The three work branches in the diagram are real branches of iteration 5; the iteration had more than three.
- The main checkout stays on the iteration branch and stays clean. Nobody edits there; it is used only to create worktrees and to merge reviewed work.
- A subagent checks `git branch --show-current` before every commit and push, and stops if it does not print its own work branch.
- A branch is a property of a checkout, so two actors in one checkout cannot both be on the branch they think they are on. The convention exists because of this: on 2026-12-01 two actors shared one checkout and a commit landed on the wrong branch ([parallel work](../development/parallel-work.md#why)).
- As the rule, at most two subagents build at the same time on the maintainer's Mac; three only when the main agent is certain that the packages share no code, by the maintainer's decision of 2027-01-01 ([ADR-0034](../decisions/adr/0034-work-in-parallel-in-separate-worktrees.md#later-decision-2027-01-01)). A clean GPUI release build used about 1.3 GB of memory and all 10 cores in the measurement on that page, and two at once gained nothing over one after the other.
- A benchmark needs the machine to itself: no other build or test run, mains power, the screen awake, and no `osascript` (it raises permission dialogs). Those are the conditions in [how an iteration runs](../project/iteration-process.md#conditions-for-a-run).

## Rules that came from something that went wrong

Several rules are visible answers to a specific event, and the record says which:

- One worktree per actor: the shared checkout of 2026-12-01 (above).
- "CI green on three platforms before a merge", and then the local CI script: GitHub gave the macOS jobs no runner for a stretch on 2026-12-09, and the maintainer asked for a way to run the Mac checks locally. See [local CI](../development/local-ci.md) and the section "Checks" of the [iteration 3 report](../project/iterations/iteration-3.md).
- Screenshots with the path redacted, and a personal-data check in the benchmark script: the check stopped both benchmark runs of iteration 3 because it matched the machine's short host name inside the hardware model string. The maintainer decided to keep the runs and fix the check, which now ignores a name only inside the exact recorded model identifier and stops the script whenever it cannot prove the files clean ([report of iteration 3](../project/iterations/iteration-3.md), "What happened around the run").
