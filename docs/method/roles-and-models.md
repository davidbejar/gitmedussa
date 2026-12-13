# Roles and models

Who does what in this project, which model does which kind of work, and how the record shows it. It is for a developer who wants to see how work is divided between a person and several AI agents, and how a model is picked for a job. The rules behind it are in [the working rules](rules.md).

## Three roles

| Role | Who | Does | Never does |
|---|---|---|---|
| **The maintainer** | One person | Decides features, architecture, framework, security, testing and documents. Gives the go for each iteration. Tries builds by hand. Merges every pull request into `main`. Says when a version is released. | Does not write the code, by the rules of the method. |
| **The main agent** | One long Claude Code session, on the model Fable | Interviews the maintainer, plans, explains the work packages, writes the briefs, reviews what comes back, runs the benchmark and writes the report. May read the repository and the pull request state. | Implement. `CLAUDE.md`: "Fable is the project advisor. It runs the main session: it interviews, plans, briefs, reviews and reports. It does not implement." |
| **Subagents** | Many short sessions, each on one model at one effort | Write the code, the tests and the documents; review each other's work; merge reviewed work into the iteration branch; run the benchmark; look things up. | Answer a question for the maintainer, merge into `main`, tag or publish. |

A **subagent** is an AI agent that the main agent starts to do one job. It gets a written **brief** and nothing else: no memory of earlier jobs. That is why a brief must be complete. The briefs are not kept in the repository, but their standing parts are: the rules of [parallel work](../development/parallel-work.md) (work only in your own worktree, check your branch before every commit and push, never touch another worktree), the instruction in [agent tooling](../development/agent-tooling.md) to load the project's GPUI skills before writing interface code, and the conditions of a benchmark run.

The main agent is also the one who writes things down. The reports in [the iteration pages](../project/iterations/index.md) are its work, and so are the decision records of the maintainer's interviews.

### What the maintainer actually does

The maintainer's part is judgement, in short messages. Two examples from the record, in the maintainer's words. On the speed gates, on 2026-12-10: "Probably for 100k repo, we should lift a bit the gates, I am quite happy with the speed and memory footprint of the app so far." And when GitHub stopped giving the project macOS runners, on 2026-12-09: the maintainer asked whether a local CI could run the Mac checks, which became [`tools/ci-local.sh`](../development/local-ci.md) ([iteration 3 report](../project/iterations/iteration-3.md), "Checks"). Neither is a coding instruction. The maintainer tries builds by hand on the Mac, and in a Windows virtual machine when one is at hand; the reports list what was tried and what was not (nothing of fix round 0.5.1 had been seen on a screen when its report was written).

## Which model for which work

There are three subagent models in use. `CLAUDE.md` names them and ranks them: "Opus is the highest model for subagents. Every subagent launch names its model explicitly (Haiku, Sonnet or Opus); none is left to inherit the main agent's model, and forks of the main agent are not used for work." The effort (how long the model reasons) is set on every launch too.

| Model | Used for | Examples from the record |
|---|---|---|
| **Haiku**, low effort | Mechanical jobs: merging reviewed work into the iteration branch, small lookups | "Merges are done by Haiku, low" is the plan in the iteration 4 and fix round 0.4.1 reports. 57 of the 74 commits that name Haiku are merge commits. |
| **Sonnet**, medium to high effort | Most authoring and most review: views, tests, documents, benchmark runs, close-outs | Nearly every package of iteration 5 has a Sonnet author, at high effort for the engine and screen work and at medium for documents and small changes ([plan table](../project/iterations/iteration-5.md)). |
| **Opus**, high effort | Sensitive code, and the review of engine-level work | Authors and reviewers of the safe Git reads and of the watcher in iteration 3, of the release workflow in fix round 0.4.1, and the reviewers of the file-history and blame runs in iteration 5. |

The rule has a stricter side: Opus writes "sensitive code (credentials, SSH keys, tokens, and destructive Git operations such as hard reset, force push and discard)", tests first, and a second, independent subagent reviews it. The product is read-only so far, so most of that rule has not yet had its target; the code that came closest is the release workflow, which holds a token that can write to the repository, and the code that runs `git` on a repository the user opened, which may be hostile. Those are the Opus rows below. The rule becomes heavy in milestone 2, when push and pull handle credentials ([roadmap](../project/roadmap.md#milestones-2-to-4)).

Real assignments, from the plan tables of the reports (author, then reviewer):

| Package | Author | Reviewer | Report |
|---|---|---|---|
| Safe Git reads: status, working-tree diff without filters, stash listing | Opus, high | Opus, high | [Iteration 3](../project/iterations/iteration-3.md) |
| Watcher and incremental refresh | Opus, high | Opus, high | [Iteration 3](../project/iterations/iteration-3.md) |
| Git time-out: the question and the automatic stop | Sonnet, high | Opus, high | [Iteration 3](../project/iterations/iteration-3.md) |
| Release workflow | Opus, high | Opus, high | [Fix round 0.4.1](../project/iterations/fix-round-0-4-1.md) |
| File history in the core: two streamed git runs and their parser | Sonnet, high | Opus, high | [Iteration 5](../project/iterations/iteration-5.md) |
| Dark Windows title bar | Sonnet, high | Opus, high | [Iteration 5](../project/iterations/iteration-5.md) |
| History screen | Sonnet, high | Sonnet, high | [Iteration 5](../project/iterations/iteration-5.md) |
| Documents and version | Sonnet, medium | Sonnet, medium | [Iteration 5](../project/iterations/iteration-5.md) |
| Hash wrap fix | Sonnet, low | Haiku, medium | [Iteration 3](../project/iterations/iteration-3.md) |

The plan tables are the main agent's plan as explained to the maintainer before the go. The report of iteration 5 says so: they are "not separate decisions". The reports also say where the plan changed: a usage limit cut subagents off mid-task twice in iteration 3, and fresh authors and reviewers with full briefs took over.

## Commits name the model

Every commit's `Co-Authored-By` line names the model that made it, "not the main agent's model". The commits carry the maintainer's git identity as their author, so the line is the only record of which model wrote what.

Counted on `main` at `45fa4897`, with `git log origin/main --format='%(trailers:key=Co-Authored-By,valueonly)'`, which gave 1,966 commits:

| Trailer | Commits | Share |
|---|---|---|
| Claude Sonnet 5.5 | 1,229 | 62.5% |
| Claude Opus 5.5 | 579 | 29.4% |
| Claude Haiku 5.5 | 74 | 3.8% |
| Claude Fable 5.2 | 7 | 0.4% |
| No trailer | 77 | 3.9% |

The last two rows are where the rule was not fully kept, and the record can say exactly how:

- The 7 Fable commits are all from the first day, 2026-11-30: the repository's first commit (the working method, the licence), the research report, the design record, the mockups and logo, and the early README. They are the one place where the main agent's own model made commits, against the rule that it does not implement; the record does not say why.
- Of the 77 commits with no trailer, 28 are GitHub's own "Merge pull request" commits, made when the maintainer merged. 48 are merges of the iteration branch into a work branch (titles such as "Merge remote-tracking branch 'origin/iteration/...'"), made during agent work to bring a branch up to date. One is a test commit titled "Green: ..." from 2026-12-12.

The trailers are self-declared. Every commit has the maintainer's name as author, so Git alone cannot show who wrote what. The model named in `Co-Authored-By` is written by the agent that made the commit, so it is a statement, not a proof. The rule says the maintainer writes no code; the repository holds nothing that contradicts it, and nothing that proves it.

Counting commits is a rough way to weigh the models: a Haiku merge is not worth a Sonnet feature. The count shows who touched the history, not who did how much of the thinking.

## What the labels are for

Because the maintainer cannot see inside a subagent, every launch is labelled where the maintainer can see it. The description of a subagent starts with its model and effort, as in `[opus·high] Build the diff view`. The pull request of an iteration carries the table of subagents with their model, effort, tokens and duration where the main agent recorded it ([overview](overview.md#what-it-produced) says which pull requests do).

## The advisor and the skills

`CLAUDE.md` also names the **advisor tool**, a stronger reviewer model that the main agent can consult. Like the subagents, it "may look up facts and prepare the questions" but never answers for the maintainer, and its output "is never presented as a decision". The project also keeps two **skills** for the agents that write interface code, `gpui-rules` and `gpui-test`: written knowledge about the exact version of GPUI the product uses, checked by a script against that source. [Agent tooling](../development/agent-tooling.md) explains why they exist: GPUI has almost no documentation, and models know other versions from their training.
