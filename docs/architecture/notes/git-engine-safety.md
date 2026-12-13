# The Git engine's safe reads and typed runs

How the Git engine reads an untrusted repository without running its programs: the filter switch-off, the work-tree rule, the typed runs and what they guarantee. An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0045](../../decisions/adr/0045-never-run-external-diff-programs-or-textconv.md), [ADR-0068](../../decisions/adr/0068-ask-the-user-after-30-seconds-of-git-silence.md), [ADR-0070](../../decisions/adr/0070-never-run-programs-a-repository-names.md), [ADR-0076](../../decisions/adr/0076-switch-off-every-filter-driver-for-working-file-reads.md), [ADR-0076](../../decisions/adr/0076-switch-off-every-filter-driver-for-working-file-reads.md), [ADR-0078](../../decisions/adr/0078-read-only-a-work-tree-that-belongs-to-the-repository.md), [ADR-0079](../../decisions/adr/0079-allow-only-typed-git-runs.md), [ADR-0080](../../decisions/adr/0080-threat-model-for-reading-a-repository.md), [ADR-0080](../../decisions/adr/0080-threat-model-for-reading-a-repository.md), [ADR-0088](../../decisions/adr/0088-strip-git-variables-from-gits-environment.md), [ADR-0088](../../decisions/adr/0088-strip-git-variables-from-gits-environment.md). Moved whole from "PROPOSAL, in use: iteration 2 diff and details choices" (the paragraphs after the table), "PROPOSAL, in use: iteration 3 safe reads of the work tree and the stashes" and the "Typed runs (package 2b)" part of "PROPOSAL, for the maintainer: threat model for reading a repository" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

Not done in iteration 2, now decided for iteration 3 (see "Iteration 3: left panel, uncommitted
changes, automatic refresh" below): protection of working-tree diffs against clean filters;
`stash` and `reflog` have no safe builder. Still open, not decided there: signature display would
start `gpg.program`; the work-tree check and replacing `GIT_IMPLICIT_WORK_TREE` with `--bare`.
A hung `git --version` or `git rev-parse` in the open step cannot be cancelled by the program,
but since iteration 3 it is stopped like every other run: one-shot, streamed or on a long-lived
reader, a run has a silence watchdog (the user is asked after 30 seconds without output, a
refresh is stopped after 45; see `git/silence.rs`). `DRAIN_LIMIT` (1 MiB) is an estimate.

Since then, in iteration 3 (package 2): the work-tree check is done (see "Which work tree is
read" below); replacing `GIT_IMPLICIT_WORK_TREE` with `--bare` was not needed by the iteration 3
reads and is left as is.

Built in iteration 3 (package 2) and awaiting the maintainer's review. Git versions below are
2.31.0 (the source read) and 2.54.0 (this Mac, where the experiments ran).

**Do `git status` and a working-tree diff run filters? Yes.** Experiment: a file with a clean
filter whose modification time changed but whose size did not (or a racily clean one) makes a
plain `git status` and a plain `git diff` run the clean filter, twice. The 2.31.0 source says
why: `ie_modified` (`read-cache.c`) finds the stat data changed and calls
`ce_modified_check_fs`, then `ce_compare_data`, then `index_fd` (`object-file.c`), then
`convert_to_git` (`convert.c`), which runs `apply_filter`. That is the clean command or the
long-running process. The same path runs for `ls-files --modified` and for the "is this
submodule dirty" check, which runs `git status` inside each submodule with the submodule's own
config.

**How it is stopped.** `apply_filter` runs nothing when the command is empty (`cmd && *cmd`,
`drv->process && *drv->process`). Before each run that reads working files (`status`,
`ls-files`), gitMedussa lists the filter drivers the repository's config knows
(`git config -z --includes --get-regexp '^(filter\..+|core\.autocrlf)$'`) and sets, for each
one, `clean`, `smudge` and `process` to empty and `required` to `false` (a required filter that
runs nothing makes Git stop with "clean filter failed"), through `GIT_CONFIG_COUNT` and its pairs.
Environment pairs are not split at `=`, so any driver name passes. `core.useBuiltinFSMonitor` is
also set to `false`. Submodules: `--ignore-submodules=dirty` stops Git from running `status`
inside them; a new commit checked out in a submodule is still shown. These are fixed parts of the
typed runs `Status`, `IgnoredFolders`, `IndexSizes` and `Untracked` (package 2b; `IgnoredFolders`
from iteration 3): no caller can add an option or a variable to them, and a `ConversionConfig`
can only come from the config read itself.
Proven by tests that first show plain Git running each trap (`tests/work_tree_runs.rs`,
`tests/work_tree_traps.rs`, and the engine's `git/run/hostile.rs`).

As built today (checked 2026-12-13): `tests/work_tree_traps.rs` first shows plain Git firing every trap except the pager (the filters, textconv, external diff, fsmonitor and hooks), then shows that the product's work-tree reads fire none. `git/run/hostile.rs` shows plain Git firing only some of its traps (`diff.external`, `diff.t.command`, textconv, the process filter, the signature program, `core.fsmonitor` and the `clean-g` filter); for the others it shows only that nothing was started.

**What it costs.** Without the filter, a filtered file whose stat data changed but whose content
did not shows as modified (Git LFS files after a checkout, for example). gitMedussa leaves such an
entry out when only the filter could tell: a plain unstaged modification of a regular file whose
`filter` attribute names a driver with a clean or process command, and whose size recorded in the
index (`ls-files --debug`) is 0 or equals its size on disk (a size of 0 for the empty blob with a
non-empty file is a change and is listed). These are counted (`WorkTreeStatus::filtered_unknown`);
racily clean files, written in the same second as the index, are among them. A file whose size did
change is listed. Its diff is "not available" (`WorkTreeDiff::UsesFilter`), as is one with a
`working-tree-encoding` other than UTF-8 (`UsesEncoding`). The diff of the file on disk is made by
gitMedussa from the index blob and the file it reads itself, with Git's line-ending and `ident`
conversion ported from `convert.c`.

**Only the runs the product needs.** Package 2b replaced the allow-list and its option checks
with typed runs (see "Typed runs" in the threat model below): the engine can start only the
command lines of its own fixed templates, so `diff`, `difftool`, `grep`, `hash-object`, `stash`,
`reflog`, any other subcommand, any option such as `--output`, `--remerge-diff`, `-v` on
`status` or `--edit` on `config`, and any format or variable a caller would add can no longer be
expressed at all.

**Which work tree is read.** Only one whose own `.git` is this repository's git dir (the folder,
or a "gitdir:" file), and only when the opened folder is inside it. A `core.worktree` naming a
folder above or beside the opened one is not read.

**Residual gap.** The config is read once before each run; a change between that read and the run
(a new driver) is not covered.

**Typed runs (package 2b).** Nobody outside the Git engine can express a Git run. The engine
(`crates/gitmedussa-core/src/git/run.rs`) holds a closed set of typed runs, one per run the product
makes: `--version`, the open (`rev-parse`), the history (`log`), the refs, `HEAD`, the remotes,
four tracking listings (`for-each-ref`: the upstreams with every tip, every count, the count of one
branch, and the count of a batch of named branches), the two object readers (`cat-file --batch` and
`--batch-check`), `check-attr`, the conversion config read (`config`, which since the fix round
after iteration 3 also reads `core.ignoreCase`), the `core.ignoreCase` read (`config --type=bool
--get`, added by fixes package B; since the fix round, made only for a value whose meaning differs
between the supported Git versions or that Git refuses), the changed files (`diff-tree`, two runs),
the stashes (`log -g`, which the history load runs in a reftable repository only), the ref format
(`rev-parse --show-ref-format`), `status`, the ignored folders for the file watcher (`status
--ignored=matching`), the index sizes and the untracked folder (`ls-files`). It builds every command
line from a fixed template; a caller passes typed values only: object ids (hex by construction), a
ref name checked like `git check-ref-format` and never starting with `-` (a single ref name on a
command line starts with `refs/heads/` by construction; the batch count's names follow `--`, are
under `refs/heads/` or `refs/remotes/`, contain no glob character, and are at most 64 names and
8 KiB, well inside the 32,767 characters of a Windows command line), paths (after `--`, with
`--literal-pathspecs`, or through stdin), numbers and closed enums. There is no public builder, no
option or format string, no environment variable and no feature flag. The engine guarantees, for
every run:

- an explicit `--format` with a `%` wherever Git would read `format.pretty` or a `pretty.<name>`
  alias; no `%G` or `%(signature)`, no `--show-signature`, `--output`, `-O`, `--remerge-diff`,
  `-v` on `status`, `--ext-diff` or `--textconv`; `config` only in two fixed read forms (the
  conversion keys with `core.ignoreCase`, and `core.ignoreCase` alone);
- `--no-ext-diff --no-textconv --submodule=short` right after `log` and `diff-tree`; every
  filter driver switched off for `status` and `ls-files`, and `--ignore-submodules=dirty` on
  `status`;
- paths read as names, never as patterns or pathspec magic: tests list `[a].txt` beside `a.txt`
  and, on unix, folders named `:(glob)x`, `:` and `:!x`, and fail without
  `--literal-pathspecs`;
- the environment: the process environment without every `GIT_*` variable (in any case) and without
  `LANGUAGE`, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS`; then the engine's fixed variables
  (`GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1`,
  `GIT_ALLOW_PROTOCOL=none`, `LC_ALL=C`); then the run's own fixed ones (`GIT_IMPLICIT_WORK_TREE=0`
  without a work tree, `GIT_FLUSH=0` for the history, the `GIT_CONFIG_COUNT` filter overrides for
  working-tree runs). Inherited on purpose: the rest of the user's own environment, which the
  user's Git reads too: the home and profile variables (`HOME`, `XDG_CONFIG_HOME`, `USERPROFILE`,
  `APPDATA`), `PATH`, the temporary folder, the loader variables (`DYLD_*`, `LD_PRELOAD`) and the
  proxy variables. Because every `GIT_*` variable goes, a user's `GIT_CONFIG_GLOBAL`,
  `GIT_CONFIG_SYSTEM` or `GIT_CONFIG_NOSYSTEM` goes too: Git then reads the default user and system
  config even if the user redirected them. Decided 2026-12-08: Git inherits the environment except
  every `GIT_*` variable and the pager and editor variables, which are removed; gitMedussa then
  sets its own fixed ones. The alternative, an allow-list of inherited variables, closer to "a
  fixed list" but at risk of breaking Git for Windows, which CI covers and this Mac cannot, was
  refused.

A table test pins the exact command line, environment, starting folder and stdin of every run. A
new run does not compile until the test's chain of samples and its list of kinds have an arm for
it; an arm that ends the chain early would hide it, so the test also counts the variants declared
in `run.rs` and fails unless the chain reaches every one. Its sample then needs a pinned row of
its own kind with the command line it builds. A second test scans the product sources for
`Command::new`, `process::Command` and `process::{..Command..}` and compares the files that name
them with an exact list. Another test runs each run against a
repository armed with trap programs (textconv, external diff, merge driver, signature programs,
pager, clean, smudge and process filters, fsmonitor, an ssh command and an upload-pack) and hostile
data (a branch `--output=x`, a tag `-t`, a remote `--upload-pack=x`, a branch `evil` beside a
`pretty.evil` alias and `format.pretty=evil`, a stash message of format directives, paths starting
with `-` or holding a line feed): no trap fires, nothing in the folder changes, no file is written.
A source scan pins the engine's command file as the only product code that starts a process (test
code and the benchmark's `footprint` and `ps` reads are listed by name).

What the engine does not guarantee: Git still reads the files a config names (included config
files, `core.attributesFile`, `core.excludesFile`, `info/attributes`) and objects through
alternates; reading is not running. The `core.worktree` residual case above stands. The config race
above stands. Before Git 2.45, `GIT_NO_LAZY_FETCH` is not honoured: in a partial clone, a read that
needs a missing object starts a `git fetch` child process, which `GIT_ALLOW_PROTOCOL=none` and
`protocol.allow=never` stop before it reaches a transport (that refusal was tested on Git 2.54
only). `Git::at(program)` runs the program the user names: that is the user's own setting, not the
repository's.

**Known gap.** In a reftable repository (Git 2.45 and newer), `CHERRY_PICK_HEAD` and
`REVERT_HEAD` are not files. A single-commit cherry-pick or revert that stops then shows no notice;
one of several commits is still found through `sequencer/todo`.
