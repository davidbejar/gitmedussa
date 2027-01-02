# Threat model: the evidence

This page is the appendix to the [threat model](threat-model.md). It holds, for every row of the
threat model, the full detail: the Git settings involved, what the code does, the tests by name,
the links to the source, and what risk is left. The rows carry the same numbers (T1, T2, ...) and
the same status as on the main page. The status words are explained in
[How to read the status](threat-model.md#how-to-read-the-status).

Sources are linked to the files on `main`. A test is named so it can be found in the linked file.

## How this model was made

**Who wrote and checked it.** An AI agent wrote this model from the code of version 0.5.1 (`main`
at `45fa4897`). A second AI agent, which did not write it, checked it against the code, the tests,
the workflow files and the repository's GitHub settings, read on 2026-12-13: it opened every test
then named as evidence, ran plain Git on gitMedussa's own command lines to see which traps could
fire, and named the rows where a test showed less than claimed; those rows were corrected. It
checked an earlier version; the rows added or split after its review (T28, T33, T34, T65, T78 and
the split rows) and the counts were not checked again by it. A third AI agent, which wrote none of
it, re-checked the revised pages on 2026-12-13: it opened the named tests of every row then marked Tested, except the tests in
`git/run/silence_tests.rs` (T57), of which it read only the names; it recounted the rows, ran
plain Git by hand and ran the core tests once (below). Its corrections were applied. It did not
check Windows, Git's source and release notes, Git 2.31.0, the shipped programs or the `unsafe`
code. It did not re-read the code of T53 to T55, relying on the second agent's reading, and did
not run `tests/work_tree_traps.rs` without `--ignore-submodules=dirty`. Nobody watched gitMedussa's network traffic. No human
security audit or penetration test has taken place, and the maintainer has not accepted the
model.

**How the tests were read.** The author read the main hostile-repository tests in full
(`git/run/hostile.rs`, `tests/work_tree_traps.rs`, `tests/git_env_isolation.rs`) and some others.
For the rest, the test's name and the code it covers were checked, not every line of the test. The
second agent opened every test named for a row then marked Tested. The author and the second agent
ran no test and did not start gitMedussa for this page. CI runs the workspace's tests (`cargo test --workspace --locked`)
on pull requests to `main`, on pushes to iteration branches, and when started by hand, on GitHub's
macOS and Windows machines with the Git installed there. The maintainer runs them on a Mac with
Git 2.54. gitMedussa accepts Git 2.31.0 and newer, and no test has run on Git 2.31.0. Some tests
run on Unix only; the rows say so.

**One test run.** The third agent ran `cargo test -p gitmedussa-core --locked` once on
2026-12-13, on one Mac, with Git 2.54.0 (Apple Git-157) and cargo 1.100.1: 1,731 passed, 0 failed,
14 ignored. That is one run on one Mac, of the core crate only: it does not run the tests of the
`gitmedussa` crate, such as `bidirectional_controls_are_shown_as_visible_escapes` (T44, T45),
`a_long_line_is_cut_at_the_cap_and_says_how_much_is_missing` (T50) and `tests/about.rs`.

**Plain Git, run by hand.** Some facts on these pages come from running plain Git 2.54.0 (Apple
Git-157) by hand in a scratch folder, not from a test:

- The second agent ran plain Git on gitMedussa's own command lines with `--no-ext-diff
  --no-textconv --submodule=short` removed: the changed files (`diff-tree ... --raw` and
  `--numstat`), the file history (`log ... --name-status --follow`) and the history (`log
  --format=...`). No external diff, text conversion or submodule diff program started. It also
  saw a committed `.mailmap` change the name `git blame` prints.
- The author saw Git 2.54 refuse a bare repository with `-c safe.bareRepository=explicit`, and saw
  the same `.mailmap` result.
- The third agent, by hand, not by a test, saw three more things with Git 2.54:
  - on gitMedussa's own `status` command line, written out, with `-c status.submoduleSummary=true`,
    Git started no submodule summary, while plain `git status` in the long format did (T20);
  - a filter that a submodule alone defines ran during the superproject's status without
    `--ignore-submodules=dirty` and did not run with it (T23);
  - with a committed `.mailmap`, `git -c log.mailmap=false blame --incremental` printed the mapped
    name while `log` printed the recorded one (T33).

**How the list of Git settings was made.** The settings in the first table come from `git help --config` and the
`git-config` manual of Git 2.54.0 (Apple Git-157), the Git on the machine where this page was
written. The author searched it for settings that name a command, program, helper, hook, editor,
tool, driver or shell. Git's source and the documentation of other Git versions were not checked.

**The earlier proposal.** An earlier, shorter proposal, the threat-model proposal, now
[ADR-0080](../decisions/adr/0080-threat-model-for-reading-a-repository.md) (status: working choice,
not confirmed), stays the recorded one until the maintainer decides. It lists the Git commands as of iteration 3, and does not name the file history,
`merge-base --is-ancestor` and blame commands added in iteration 5; this model covers them.

**The three layers in the code.** Every Git command is one of the typed runs in
[`git/run.rs`][run]; nothing else in the program can build a Git command (the pinning test,
`every_typed_run_has_exactly_the_pinned_command_line_and_environment` in [`pinning.rs`][pinning],
and the process scan, `only_the_engine_command_file_starts_a_process` in
[`tests/only_the_engine_starts_processes.rs`][scan]). The overrides on every command are
`GLOBAL_ARGS` and `ENV` in [`command.rs`][command]. The overrides per command are `DIFF_SAFE`
(`--no-ext-diff --no-textconv --submodule=short`, after `log` and `diff-tree`) and `BLAME` in
[`git/run.rs`][run], and the switched-off filters of [`git/work_tree.rs`][worktree].

**The test that arms every trap.** The main test,
`no_typed_run_starts_a_program_or_writes_whatever_the_data` in [`git/run/hostile.rs`][hostile],
arms a repository with a trap program for fifteen settings, runs every typed run against it, and
asserts that no trap fires and no file under the test folder changes. Before that, it shows plain
Git falling into only some of the traps: the external diff (`diff.external`,
`diff.<driver>.command`), the text conversion (for `log -p` and for `blame`), the process filter,
one clean filter, `gpg.program` and `core.fsmonitor`. For the external diff and the `log` text
conversion, that control is a command that prints a patch, which gitMedussa never runs. For the
other armed settings the test shows only that nothing started, which would also be true of a trap
that cannot fire. The header of `hostile.rs` claims more than its code shows; the rows below say
what each test shows. The working-file reads have a second armed test,
`no_read_starts_a_program_or_changes_anything_under_git` in [`tests/work_tree_traps.rs`][wttraps].

## Git configuration that runs programs

| Threat (settings) | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T1. Pager: `core.pager`, `pager.<cmd>`, `GIT_PAGER`, `PAGER` | A program runs when Git prints | `--no-pager` on every command; `PAGER` and every `GIT_*` variable removed; output goes to a pipe, never a terminal ([`command.rs`][command]) | The pinning test asserts `--no-pager` on every command. `core.pager`, `pager.log` and `pager.status` are armed in [`hostile.rs`][hostile], but a pager starts only on a terminal, so that trap cannot fire even for plain Git | Not tested, so unknown | Defended. Read in the code; a test pins the option, no test can show a pager starting |
| T2. External diff on the changed files and the history: `diff.external`, `diff.<driver>.command`, `GIT_EXTERNAL_DIFF` | A program runs when Git compares files | `--no-ext-diff` on every `log` and `diff-tree`; no `git diff` command exists among the typed runs; the variable is removed | Armed in [`hostile.rs`][hostile] and [`tests/diff_traps.rs`][difftraps] (`the_changed_files_never_run_an_external_diff_or_textconv`, `the_history_and_the_stashes_never_run_one_either`): nothing starts. The controls fire the trap with commands that print a patch (`git show --ext-diff`, `git diff`), which no typed run does. Git would not start these programs for gitMedussa's `log` and `diff-tree` commands even without `--no-ext-diff` (seen with plain Git 2.54 by the second reviewer, not by a test). The option is a second layer | None found | Defended. Tested only that nothing starts; Git would not start it for these commands anyway |
| T3. Text conversion in blame: `diff.<driver>.textconv`, `diff.<driver>.cachetextconv` | A program runs; a cache note is written | `--no-textconv` on `blame` ([`git/run.rs`][run], `BLAME`) | Plain `git blame --incremental` is shown starting the program in [`hostile.rs`][hostile], and gitMedussa's blame, with `--no-textconv`, starts nothing | None found | Defended. Tested |
| T4. Text conversion on the changed files and the history: the same settings | A program runs; a cache note is written | `--no-textconv` on `log` and `diff-tree`; `cat-file` is never asked for `--textconv` | For `log` and `diff-tree` the controls print a patch (`log -p`, `diff-tree -p --textconv`), which no typed run does: the tests ([`hostile.rs`][hostile], [`diff_traps.rs`][difftraps]) show that nothing starts, not the option at work | None found | Defended. Tested only that nothing starts; Git would not start it for these commands anyway |
| T5. Filters: `filter.<driver>.clean`, `.smudge`, `.process`, `.required` (Git LFS is one) | A program runs when Git reads a working file | For `status`, `ls-files` and the blame of a file on disk, every filter the configuration defines gets `clean`, `smudge` and `process` emptied and `required=false` through `GIT_CONFIG_COUNT` (`neutralising_env` in [`git/work_tree.rs`][worktree]). Too many filters, or a name too long for the 16 KiB budget, refuses the read instead. | In [`work_tree_traps.rs`][wttraps] plain Git is first shown falling into every filter trap (clean, smudge, process, and filters from an included file, `info/attributes` and `core.attributesFile`, also in a submodule), then gitMedussa's reads start none. In [`hostile.rs`][hostile] the process filter and one clean filter are shown firing (the process filter also for the blame of a file on disk); the other clean filter and the smudge filter are armed but not shown firing. `too_many_drivers_fail_closed` and `a_driver_name_too_long_fails_closed_and_says_so` in [`git/work_tree.rs`][worktree] | A filter added between the configuration read and the run (T6) | Defended. Tested |
| T6. A filter added during a read | Someone who can write the repository folder while you read it (A4, or anyone with write access to a shared folder) adds a filter after gitMedussa read the configuration and before Git runs | Nothing: the configuration is read once per command | Not tested | A program can run if the repository changes at that moment | Not defended. Read in the code |
| T7. File-system monitor: `core.fsmonitor`, `core.fsmonitorHookVersion`, `core.useBuiltinFSMonitor` | A hook program or daemon starts when Git reads the index | `-c core.fsmonitor=` (empty means none in every Git version, as the code's comment says; not checked in Git's source) on every command; `core.useBuiltinFSMonitor=false` for the working-file reads | Armed and shown firing in [`hostile.rs`][hostile] and [`work_tree_traps.rs`][wttraps], also for a submodule; `a_repository_cannot_make_git_status_run_its_fsmonitor_hook` in [`open_tests.rs`][opentests] has a control with the same command | None found | Defended. Tested |
| T8. Signature program: `gpg.program` | A program runs to check a signed commit | `-c log.showSignature=false`; no format asks for `%G` or `%(signature)`; no `--show-signature` | Armed on a signed commit and shown firing in [`hostile.rs`][hostile]; `a_repository_cannot_make_git_log_run_its_signature_program` in [`open_tests.rs`][opentests] (same command as its control) | None found | Defended. Tested |
| T9. Other signature programs, `gpg.<format>.program`: `gpg.ssh.program`, `gpg.x509.program` | A program runs to check a signed commit | As T8 | Armed in [`hostile.rs`][hostile] but not shown firing: nothing starts | Not tested, so unknown | Defended. Tested only that nothing starts |
| T10. Signing key command: `gpg.ssh.defaultKeyCommand` | A program runs when Git signs | No command signs anything | Not tested | Not tested, so unknown | Not reachable. Read in the code |
| T11. Format aliases: `pretty.<name>`, `format.pretty` | A format the repository chose asks for signature checks | Every `--format` holds `%`. The code's comment says Git's `pretty.c` then reads it as a format of its own and never looks up an alias, and that an explicit format means `format.pretty` is never read ([`git/run.rs`][run]) | The pinning test asserts every command's exact format. That a format holding `%` skips aliases is from the code's comment, not checked in Git's source here and not shown by a test. `pretty.evil` (asking for `%G?`) and `format.pretty=evil` are armed in [`hostile.rs`][hostile], but together with `log.showSignature=true`, so the control cannot show which of the two would fire | Not tested, so unknown | Defended. Read in the code; a test pins the formats |
| T12. Merge driver: `merge.<driver>.driver` | A program runs during a merge or `--remerge-diff` | No command merges; no `--remerge-diff` | Armed in [`hostile.rs`][hostile] through `.gitattributes`, never shown firing: no command merges, so the test shows only that nothing started | Not tested, so unknown | Not reachable. Tested only that nothing starts |
| T13. Lazy fetch of a partial clone | The network is used; a remote helper runs | `-c protocol.allow=never`, `GIT_ALLOW_PROTOCOL=none` (which beats a repository's `protocol.<name>.allow`) and `GIT_NO_LAZY_FETCH=1` on every command ([`command.rs`][command]) | `a_partial_clone_does_not_fetch_missing_objects` and `a_partial_clone_that_allows_its_own_protocol_still_does_not_fetch` in [`open_tests.rs`][opentests] show that no fetch happens. They read through the engine's own start of a command (`in_repository`) with `cat-file -p`, not through gitMedussa's `cat-file --batch` command; the second test has no plain-Git control | `GIT_NO_LAZY_FETCH` needs Git 2.45 (as the code's comment says); on older Git the protocol settings alone stop the fetch, tried on Git 2.54 only | Defended. Tested, through the engine with `cat-file -p` |
| T14. Transport settings: `core.sshCommand`, `ssh.variant`, `core.gitProxy`, `remote.<name>.uploadpack`, `remote.<name>.receivepack`, `remote.<name>.vcs` (remote helpers), `url.<base>.insteadOf`, `http.proxy`, `remote.<name>.proxy`, `protocol.<name>.allow` | A program runs or the network is used | No command fetches, pushes or clones; the protocol settings of T13 apply as well | `core.sshCommand`, `remote.origin.uploadpack` and a remote named `--upload-pack=x` are armed in [`hostile.rs`][hostile], but no command fetches, so those traps cannot fire. The other settings are not armed | Not tested, so unknown | Not reachable. Tested only that nothing starts, for three settings |
| T15. Credentials: `credential.helper`, `credential.<url>.*`, `core.askPass`, `GIT_ASKPASS`, `SSH_ASKPASS` | A helper program runs, or a password prompt appears | No transport is reachable, so Git never asks for a credential; `GIT_TERMINAL_PROMPT=0`; `GIT_ASKPASS` (as a `GIT_*` variable) and `SSH_ASKPASS` removed | The removal of the variables: `inherited_git_variables_and_program_names_do_not_reach_git` in [`tests/git_env_isolation.rs`][envtest]. No credential-helper trap is armed in any test | Not tested, so unknown | Not reachable. Read in the code |
| T16. Editors: `core.editor`, `sequence.editor`, `GIT_EDITOR`, `EDITOR`, `VISUAL` | An editor program runs | No command opens an editor; the variables are removed | Variables: [`git_env_isolation.rs`][envtest]. The configuration settings are not armed | Not tested, so unknown | Not reachable. Read in the code |
| T17. Hooks during the working-file reads: the `hooks` folder, `core.hooksPath` | A hook program runs on an event such as an index write (`post-index-change`), a ref update (`reference-transaction`) or a checkout | No read writes the index, a ref or the working files; `GIT_OPTIONAL_LOCKS=0` stops the index refresh that `status` would otherwise write | `core.hooksPath` with `post-index-change`, `reference-transaction` and `post-checkout` hooks (and a submodule's own `post-index-change`) is armed in [`work_tree_traps.rs`][wttraps]. The hooks share one marker file ([`tests/support/mod.rs`][support], `marker_hook`), and plain `git status` and `git diff` are first shown setting it off, which shows that at least one of them ran, not each. Then these reads set off none: status, the staged, unstaged and untracked diffs, the untracked listing and the stash reads | A hook on an event the reads do cause would be caught only for these reads; the control does not show each hook firing | Defended. Tested; the control shows that at least one hook ran, not each |
| T18. Hooks during the other commands: the `hooks` folder, `core.hooksPath`, `hook.<name>.command` (hooks defined in configuration; documented in Git 2.54's `git hook` manual, the version that added it not checked) | A hook program runs | No command writes the index, a ref or the working files, so no event that runs a hook happens; `GIT_OPTIONAL_LOCKS=0` stops the index refresh that `status` would otherwise write, as in T17 | For the ignored-folder status, the blame of a file on disk, the history, the refs, the file history and the other commands, no hook is armed anywhere. [`hostile.rs`][hostile] asserts that no file changes on a repository with stale index data, which shows that no write happened (and `post-index-change` runs only on an index write), not that no hook ran. `hook.<name>.command` is armed nowhere | A Git version that runs a hook on an event these commands do cause would not be caught | Defended. Read in the code; a test shows no index write |
| T19. Aliases: `alias.*` | A shell command runs in place of a Git command | Every command names a built-in Git command; Git's documentation says aliases that hide existing Git commands are ignored | Not tested | Not tested, so unknown | Not reachable. Not verified: from Git's documentation, no test |
| T20. Submodule summary: `status.submoduleSummary` | `status` starts a `git submodule summary` child | Git's documentation enables the summary for the long format only; the reads use `--porcelain=v2` | Not armed | Not tested, so unknown | Not reachable. Not verified: from Git's documentation, no test |
| T21. Settings read only by commands gitMedussa never runs: `diff.tool`, `difftool.<tool>.cmd`, `merge.tool`, `mergetool.<tool>.cmd`, `interactive.diffFilter`, `guitool.<name>.cmd`, `browser.<tool>.cmd`, `help.browser`, `web.browser`, `instaweb.browser`, `man.<tool>.cmd`, `sendemail.*Cmd`, `trailer.<key>.cmd` and `.command`, `tar.<format>.command`, `submodule.<name>.update` with `!command`, `gitcvs.dbDriver`, `gc.recentObjectsHook` | A program runs | Each is read only by a Git command that is not among the typed runs (difftool, mergetool, `add -p`, gui, help, instaweb, send-email, interpret-trailers, archive, submodule update, cvsserver, gc and repack) | The pinning test shows which commands exist; no trap is armed for these settings | Not tested, so unknown | Not reachable. Read in the code |
| T22. Server side and maintenance: `core.alternateRefsCommand`, `uploadpack.packObjectsHook`, `gc.auto`, `maintenance.auto` | A program runs, or automatic maintenance rewrites the repository | These are read by fetch, receive-pack, upload-pack and by the commands that run automatic maintenance after a write; none is run. Git's documentation says `uploadpack.packObjectsHook` is ignored in a repository's own configuration | Not tested | Not tested, so unknown | Not reachable. Read in the code |

**Attributes from committed content.** A1 controls `.gitattributes`, which can select a filter, a
text conversion or a merge driver, but cannot define the program: that needs configuration (A2, or
your own global configuration). The rows above cover both halves. Attributes are read by Git and by
gitMedussa's own `check-attr` command; reading attributes runs nothing ([`hostile.rs`][hostile]
runs `check-attr` on the armed repository).

## Submodules

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T23. A submodule's own configuration, during `status` | A program runs inside the submodule | `--ignore-submodules=dirty` on `status` keeps Git from running `status` inside it. The filters of T5 are switched off in the submodule too, but only those whose names the superproject's configuration also defines | [`work_tree_traps.rs`][wttraps] arms the submodule (filters, an included filter, `core.fsmonitor`, `core.hooksPath`) and shows plain `git status`, run inside the submodule, falling into them; gitMedussa's reads then start none. The submodule's filters have the superproject's names, so the superproject's overrides, which the child run inherits, hold them off even without `--ignore-submodules=dirty`: the test does not show that option at work. With plain Git 2.54 a filter the submodule alone defines ran during the superproject's status without the option and did not run with it (seen by a third reviewer, by hand, not by a test) | A submodule filter under a name of its own is held off by one option. The pinning test fixes the option; no test shows it at work | Defended. Tested only that nothing starts |
| T24. A submodule's own configuration, during the changed files and the history | A program runs inside the submodule | `--submodule=short` on `log` and `diff-tree` keeps Git from running a child diff in the submodule | `the_changed_files_never_let_a_submodule_run_its_external_diff` in [`diff_traps.rs`][difftraps]: nothing starts. Its control is `git log -p`, a patch, which gitMedussa's `diff-tree --raw`/`--numstat` does not print. With `diff.submodule=diff`, plain Git did not start the submodule's external diff for `diff-tree --raw`/`--numstat` either (seen by the second reviewer, not by a test); the history was not tried with a submodule, by hand or by a test. [`hostile.rs`][hostile] sets `diff.submodule=diff` but has no submodule, so that setting shows nothing there | None found | Defended. Tested only that nothing starts, for the changed files; the history is not tested with a submodule |
| T25. A submodule, during the file history and blame | A program runs inside the submodule | The file history uses the same options as T24 (`DIFF_SAFE` in [`git/run.rs`][run]); nothing specific was found for blame | No test uses a submodule with these commands | Not tested, so unknown | Unknown. Not verified; no test with a submodule |

## Repository location and ownership

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T26. A repository owned by another user account (A4, a shared folder) | Its configuration is trusted | Opening runs Git's own repository discovery with Git's ownership check active; a refused repository is never opened and you are told why. Later commands pass `--git-dir`, which skips the check, so the check at open is the only one (`in_repository` in [`git/run.rs`][run]) | `a_repository_owned_by_someone_else_is_dubious_ownership_not_not_a_repository` in [`git/repo.rs`][repo], on the Git of the machine that runs it | Does not help with repositories you own. Git has this check; when it was added, and in which versions, was not verified here. gitMedussa accepts Git from 2.31.0, and on a Git without the check nothing stops this case | Defended. Tested, on a Git that has the check |
| T27. A bare repository inside a clone (A1 becomes A2) | Opening that folder, or a folder inside it, makes Git read a configuration the clone supplied | Nothing specific: Git's discovery finds it; the overrides on every command still apply. gitMedussa does not set `safe.bareRepository` | Not tested | The settings that no test shows refused on gitMedussa's own command (T9 to T12, T14 to T16, T18 to T22) would then be in the clone's hands. Git's own `safe.bareRepository=explicit`, set in your global configuration, makes Git refuse such a folder; Git's documentation says it is respected only in your system or global configuration or on the command line, not in a repository's own configuration | Not defended. Read in the code |
| T28. A `.git` file (`gitdir:`) or a linked worktree's `commondir` naming another folder (A2) | The view shows another repository on your disk that the folder names, and Git reads that repository's configuration | Opening uses Git's own discovery (`OPEN` in [`git/run.rs`][run]), which follows them; later commands pin that Git folder. This is reading, like alternates (T31) | `a_linked_worktree_opens_with_its_own_git_dir_and_the_shared_common_dir` in [`open_tests.rs`][opentests] shows that a linked worktree is followed to its shared folder, as intended | A folder can make gitMedussa show, and Git configure itself from, another repository on your disk | Not defended. Tested that it is followed, as a feature |
| T29. `core.worktree` pointing elsewhere | Reads go to another folder or another repository | The working folder Git reports is pinned with `--work-tree` on every command; working files are read only when the opened folder is inside that working folder and it claims this Git folder (`readable_work_tree`) | `a_core_worktree_inside_another_repository_does_not_redirect_the_reads` and the related tests in [`open_tests.rs`][opentests] (the history and refs stay this repository's); `a_work_tree_elsewhere_than_the_opened_folder_is_not_read` and `a_work_tree_above_the_opened_folder_is_not_read` in [`tests/work_tree_status.rs`][wtstatus] (the working files of a folder you did not open are not listed or read) | The case of T30 | Defended. Tested |
| T30. `core.worktree` naming a folder above the opened one | gitMedussa reads files from that folder | If `core.worktree` names a folder above the opened one, and that folder holds a `.git` pointing back at this Git folder, the check of T29 passes | Not tested | gitMedussa reads files from that folder | Not defended. Read in the code |
| T31. Alternates: `objects/info/alternates` | Git reads objects from another folder the repository names, and gitMedussa can show them | Nothing: Git reads them; this is reading, not running | Not tested | A repository can make objects from another repository on your disk appear in the view, if it knows the path. Nothing leaves your computer | Not defended. Read in the code |
| T32. Files a configuration names: `include.path`, `includeIf`, `core.attributesFile`, `core.excludesFile`, `mailmap.file`, `mailmap.blob`, `blame.ignoreRevsFile` | Git reads a file outside the repository | Git reads them; none runs a program. `--no-ignore-revs-file` clears the blame list; `log.mailmap=false` for the history | `the_ignore_case_read_runs_nothing_a_value_names` in [`hostile.rs`][hostile] (an included file outside the repository); [`work_tree_traps.rs`][wttraps] (an included `core.attributesFile`): nothing runs | The content changes what is shown (attributes, ignored files, names in blame), not what runs | Not defended. Tested that nothing runs |
| T33. A committed `.mailmap` (A1) | The blame gutter shows another name and email than the one recorded in the commit, and than the graph shows | Nothing: blame applies the repository's mailmap. `BLAME` does not switch it off, and `log.mailmap=false` ([`command.rs`][command]) does not reach blame; the history shows the recorded names | Not tested. Seen with plain Git 2.54: with a committed `.mailmap`, `git -c log.mailmap=false blame --incremental` printed the mapped name and email | Names in blame can be chosen by the repository | Not defended. Read in the code |
| T34. Replace refs and grafts: `refs/replace/*`, `info/grafts` (A2) | The graph and the details show a history that differs from the stored commits | Nothing: no command passes `--no-replace-objects`, and `GIT_NO_REPLACE_OBJECTS` would be removed with every `GIT_*` variable. The code's comment says replace refs apply on purpose, as for your own Git ([`command.rs`][command]) | Not tested | The history shown can be chosen by the repository | Not defended. Read in the code |
| T35. SHA-256 repositories | Misread object ids | Refused at open | `a_sha256_repository_is_unsupported` in [`open_tests.rs`][opentests] | None found | Defended. Tested |

## Names and paths on Git command lines

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T36. A branch, tag or remote named like an option (`--output=x`, `-t`, `--upload-pack=x`) | Git reads the name as an option and writes a file or runs a program | Object ids are hex by construction; a ref name is checked like `git check-ref-format`, never starts with `-`, and on the command line starts with `refs/heads/` or follows `--` | All these names armed in [`hostile.rs`][hostile]; `a_batch_is_refused_when_empty_past_its_bounds_or_outside_the_branch_folders` and `the_names_of_a_batch_follow_the_end_of_the_options_in_order` in [`pinning.rs`][pinning] | None found | Defended. Tested |
| T37. A file name that starts with `-`, holds a line feed, or looks like a pattern or special path syntax (`[a].txt`, `:(glob)x`, `:!x`) | Git reads it as an option or a pattern and acts on other files | Paths follow `--`, with `--literal-pathspecs`, or go through standard input | [`hostile.rs`][hostile]; `a_path_is_never_a_pattern` (the special names on Unix only). The line-feed name is created on Unix only | None found | Defended. Tested |
| T38. A path for file history or blame that is not one file name (empty part, `.`, `..`, NUL; on Windows `\`, `:` or not UTF-8) | Git is asked about another file | Refused before any process starts (`blame_path_refusal`, `log_path_arg` in [`git/run.rs`][run]) | `a_blame_path_that_is_not_one_file_name_is_refused` and `a_backslash_and_a_colon_are_not_part_of_a_name_on_windows_only` in [`pinning.rs`][pinning] | None found | Defended. Tested |

## Working files read by gitMedussa itself

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T39. A tracked path through a symbolic link or `..` | gitMedussa reads and shows a file outside the repository | Paths are joined part by part and refused if a part is empty, `.` or `..`; every folder on the way must be a real folder; the last part is opened with `O_NOFOLLOW` (a flag that refuses to open a symbolic link) on macOS, and must be a regular file ([`work_tree/disk.rs`][disk]) | `paths_that_leave_the_work_tree_are_refused`; `symlinks_are_never_followed` (Unix only) | Windows: T40 | Defended. Tested, on Unix |
| T40. The same through a Windows junction (a link-like folder) | As T39 | The last part is opened with `FILE_FLAG_OPEN_REPARSE_POINT`, and every folder on the way must be a real folder ([`work_tree/disk.rs`][disk]) | Not tested on Windows | Not tested, so unknown | Defended. Read in the code; no test on Windows |
| T41. A folder in the middle of the path swapped for a link between the check and the open | As T39 | Not defended | Not tested | gitMedussa could read a file outside the repository | Not defended. Read in the code |
| T42. A named pipe or device in place of a file | The read never returns | Only regular files are opened, with `O_NONBLOCK` on macOS | `a_named_pipe_is_never_opened` (Unix only) | None found | Defended. Tested, on Unix |
| T43. A file that is huge or keeps growing | Memory runs out | Reads stop at a cap | `a_read_stops_one_byte_past_the_cap`, `a_file_that_grows_while_it_is_read_is_cut_at_the_cap` | None found | Defended. Tested |

## Text shown in the interface

gitMedussa draws all text itself with GPUI (the user-interface library, from the Zed editor
project, that draws the windows). There is no terminal in the window, so terminal escape sequences
in a message or a file name are not read as commands. What is drawn differs by place:

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T44. Control characters and bidirectional controls (invisible characters that reverse the display order of text, for example U+202E) in the diff body and the File view body | Code reads differently from how it is stored | Control characters are drawn as their visible pictures; the twelve bidirectional control characters are drawn as `<U+202E>` and so on. This clean-up is in [`diff/display.rs`][display] and is used only by `diff/body.rs` and `history/file_view/body.rs` | `bidirectional_controls_are_shown_as_visible_escapes` | None found | Defended. Tested |
| T45. Zero-width characters (U+200B, U+2060) in the diff body and the File view body | Two lines that look the same differ | Drawn as they are | The same test asserts that they are drawn as they are | Hidden differences in a diff | Not defended. Tested |
| T46. The characters of T44 and T45 in commit subjects and messages, author names, branch and tag names, file names in the lists, stash messages, the blame gutter | A name or message displays as something else (for example a reversed file extension) | Decoded as UTF-8, invalid bytes replaced (for example `lossy` in [`commit_details/format.rs`][format]); no clean-up of bidirectional or invisible characters was found for these places | Not tested | Misleading names and messages | Not defended. Read in the code |
| T47. How GPUI orders right-to-left and bidirectional text | Unknown display order | Not examined | Not tested | Not examined | Unknown. Not verified |
| T48. "Copy file path" on a file whose name holds a line feed or control characters | Pasting the copied path into a terminal could run a command | The path is copied as it is when it is valid UTF-8 (`text_of` in [`shell/file_menu.rs`][filemenu]); a path that is not UTF-8 cannot be copied | Not tested | Depends on the terminal you paste into | Not defended. Read in the code |

## Resource exhaustion

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T49. Huge files and diffs | Memory and time run out | A diff over 20,000 lines or 5 MiB is not loaded until you ask; "Load anyway" is refused above 500,000 lines in total or 1 GiB a side ([`diff/limit.rs`][limit], `details/file.rs`) | `defaults_are_20000_lines_and_5_mib` and the other tests in [`diff/limit.rs`][limit] | After "Load anyway", up to about 1 GiB a side may be held | Defended. Tested |
| T50. Long lines (a minified file) | The text system slows down | At most 4,096 bytes of a line are drawn, with a marker ([`diff/display.rs`][display]); word-level marks stop at 4,096 bytes or 1,024 words | `a_long_line_is_cut_at_the_cap_and_says_how_much_is_missing` | None found | Defended. Tested |
| T51. Huge commit fields | Memory | Author names and emails cut at 1 KiB, subjects at 2 KiB ([`load/record.rs`][record]); a commit read is capped at 256 KiB and its message at 64 KiB ([`commit_object.rs`][commitobj]) | `a_huge_author_name_and_subject_are_cut_not_refused`, `a_very_long_message_is_cut_and_flagged_on_a_character_boundary` | None found | Defended. Tested |
| T52. Enormous histories | Memory and time | The history is streamed; the design and the benchmark aim at about 100,000 commits and a few hundred branches | The benchmark on the maintainer's Mac only | Beyond that scale, not measured | Unknown. Not verified beyond the benchmark |
| T53. Many refs, a huge configuration, many remotes | Memory | These commands (`Refs`, `Head`, `Remotes`, `ConversionConfig`, `IgnoreCase`, `RefFormat`, `Attributes`, `IndexSizes`, `Stashes`) collect Git's whole output in memory: there is no cap on Git's output in general (`Repository::run` in [`git/run.rs`][run]) | Not tested | A repository with millions of refs is read whole | Not defended. Read in the code |
| T54. A commit that changes a very large number of files | Memory | The changed-files list of a commit is streamed with a 1 MiB cap per field but no cap on the number of files; stash lists are capped at 1,000 files | Not tested | Memory grows with the file count | Not defended. Read in the code |
| T55. Compressed objects that expand hugely | Memory | Git decompresses; gitMedussa asks for an object's size first and does not read an object over the cap the caller gives ([`git/object_reader.rs`][objreader]) | Not looked for | Git's own memory use is outside gitMedussa | Defended. Read in the code |
| T56. Git's error output | Memory | 16 KiB of each command's error output is kept, the rest discarded ([`git/stream.rs`][stream]) | `stderr_is_drained_but_only_the_head_is_kept` in [`git/stream.rs`][stream] (the kept part is exactly 16 KiB); `megabytes_on_stderr_do_not_block_a_run` and `a_failure_after_a_stderr_flood_keeps_a_short_excerpt` in [`command/tests.rs`][commandtests] | None found | Defended. Tested |
| T57. A Git command that stops answering | The view hangs | If a command you started prints nothing for 30 seconds, gitMedussa asks whether to keep waiting ("Keep waiting" or "Stop"). A command started by an automatic refresh is stopped after 45 seconds. Stopping kills the process group (macOS) or job object (Windows), the operating system's grouping of a process and its children, so children end too ([`git/silence.rs`][silence], [`git/tree.rs`][tree]) | `dropping_a_stream_also_kills_what_git_started` in [`command/tests.rs`][commandtests] and the tests in `git/run/silence_tests.rs` | A command that keeps printing is never stopped this way. A process that cannot be killed (for example one stuck on an unreachable network share) is given up after 30 seconds and left to the operating system | Defended. Tested |
| T58. A storm of file changes | Constant refreshing | The watcher keeps no event queue: changes are merged into a few classes, so its memory stays bounded; refreshes wait for a quiet moment ([`watch/mod.rs`][watch]) | The watcher has tests (`tests/watch_*.rs`); none was found that floods it with changes | A refresh still runs for each quiet moment | Defended. Read in the code; no flood test |

## Parser robustness

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T59. Malformed or unexpected Git output | A crash or a wrong view | Parsers return "unreadable output" errors instead of panicking. The release build stops at once on any internal error (`panic = "abort"`), so a parser panic would end the program, nothing more | Hand-written malformed cases, for example `garbage_is_unreadable_output_not_a_panic` in [`load/record.rs`][record] and `a_git_that_prints_garbage_is_malformed_output` in `tests/git_start.rs`. No fuzzing tool is used on the Git output parsers | Inputs no one wrote a test for | Defended. Tested, by examples only |
| T60. Text that is not UTF-8 | A crash or garbled text | `-c i18n.logOutputEncoding=UTF-8` asks Git for UTF-8 messages; other bytes are decoded with replacement characters; on Windows a path that is not UTF-8 is refused for file history and blame | `commit_messages_come_out_as_utf8_whatever_the_repository_says` in [`open_tests.rs`][opentests] checks the `i18n.logOutputEncoding` override; `another_encoding_is_shown_as_lossy_utf_8_and_named` in [`commit_object.rs`][commitobj] and `a_ref_name_that_is_not_utf8_is_converted` in [`load/refs.rs`][refs] check the decoding with replacement characters | None found | Defended. Tested |
| T61. `unsafe` code (Rust code outside the language's memory-safety checks) | Memory errors | Used for the operating-system calls of the file watcher (`watch/macos.rs`, `watch/windows.rs`), the process tree (`git/tree.rs`), `git/repo.rs` and the Windows title bar | Covered by the ordinary tests only | Not reviewed for this page | Unknown. Not verified |

## The settings file as input

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T62. A damaged, huge, binary or hostile `settings.txt` (A4) | A crash, a lost file | Files over 1 MiB, not text or without the header are moved aside, never overwritten; unknown and damaged lines are skipped; a link in place of the file is moved, its target untouched ([`settings/store.rs`][store]) | `fixed_seed_fuzz_never_panics_and_what_is_read_writes_back` in [`settings/text.rs`][text] (a repeatable test with random input); the backup tests in [`settings/store.rs`][store] | Inputs the random test did not produce | Defended. Tested |
| T63. A settings file that names a folder of the attacker's choice as a tab (A4) | gitMedussa opens that folder at the next start and runs Git on it | Nothing specific: the protections above apply to that repository | Not tested | Someone who can write your settings folder can already do more as you | Not defended. Read in the code; outside this model's defences |

## Environment inherited by Git

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T64. `GIT_*` variables in the environment gitMedussa was started from (`GIT_DIR`, `GIT_EXEC_PATH`, `GIT_CONFIG_*`, `GIT_SSH*`, `GIT_TRACE2*` and others) | Commands are redirected to another repository or reconfigured | Every variable whose name starts with `GIT_`, in any case, is removed, and so are `LANGUAGE`, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS` (`is_scrubbed` in [`command.rs`][command]) | [`git_env_isolation.rs`][envtest]; `git_variables_and_program_names_are_scrubbed_in_any_case` in [`command/tests.rs`][commandtests] | A variable whose name is not valid Unicode is not removed; Git's own names are ASCII. Your own limits go too (T65) | Defended. Tested |
| T65. The removal of T64 also removes your own limits: `GIT_CEILING_DIRECTORIES`, `GIT_DISCOVERY_ACROSS_FILESYSTEM` | When opening a folder, Git's search for the repository may climb further up than your own Git would | Removed with every `GIT_*` variable (`is_scrubbed` in [`command.rs`][command]) | Not tested | gitMedussa may open a repository above the folder you chose that your own Git would not find | Not defended. Read in the code |
| T66. Variables kept on purpose: `HOME`, `XDG_CONFIG_HOME`, `USERPROFILE`, `APPDATA`, `PATH`, the temporary folder, loader variables (`DYLD_*`, `LD_PRELOAD`), proxy variables | They change what Git loads or reads | Kept: they are your own setup, which your Git reads too (decided by the maintainer on 2026-12-08). Everything except the removed names is passed to Git | Not applicable | Someone who controls your environment (A4) controls Git | Not defended, by decision. Read in the code |
| T67. Your global and system Git configuration naming programs | Git runs them | Your configuration is read as Git always reads it; the `-c` overrides on every command beat it too. A `GIT_CONFIG_GLOBAL` redirection is ignored, because all `GIT_*` variables go | The overrides are pinned by the pinning test; no test arms your global configuration | Your own configuration is trusted | Defended. Read in the code; a test pins the overrides |
| T68. Trace settings (`trace2.*`, Git's own diagnostic log) in your configuration | Git writes trace files while gitMedussa reads | Nothing: your configuration. Git's documentation says these settings are read only from your system and global configuration, not from a repository's | Not tested | Git writes what your trace settings ask for | Not defended. Not verified: from Git's documentation |

## Which `git` runs

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T69. A `git` program inside the repository or the current folder | A repository supplies the program that runs | The first `git` in the absolute folders of `PATH` is used; relative and empty entries are skipped; on Windows, if none, Git for Windows' install folders. The search is made again each time the window or a background worker opens a repository ([`git/mod.rs`][gitmod], `Git::start`, called for example in [`graph/wiring.rs`][wiring]); each command then uses that absolute path, with no search per command. There is no setting for another path ([`git/locate.rs`][locate]) | `relative_and_empty_path_entries_are_skipped`, `the_first_folder_on_path_with_git_wins` and the others in [`git/locate.rs`][locate] | None found | Defended. Tested |
| T70. A malicious `git` earlier on your `PATH` (A4) | Any program runs as Git | Nothing: your `PATH` is trusted | Not applicable | Out of scope | Not defended. Read in the code; outside this model's defences |
| T71. On macOS, the app started from the Finder has the short system `PATH` | It uses Apple's `/usr/bin/git`, not one you installed with Homebrew | As designed | Not applicable | You may run an older Git than you expect | Not defended, by design. Read in the code |
| T72. On Windows, Git commands start in a folder the repository controls | A Git that looked for a helper program in the current folder would find one planted there | Every command starts in the repository's working folder, or its Git folder when there is none, on all systems (`in_repository` in [`git/run.rs`][run]); opening starts in the folder you chose. gitMedussa starts Git by its absolute path. Whether the installed Git for Windows, or the system's library lookup for it, ever looks in the current folder was not examined | Not tested on Windows | Depends on the installed Git for Windows | Unknown. Not verified |
| T73. The benchmark mode, started by you with `--bench`, runs `ps` by its bare name | A `ps` earlier on `PATH` runs | Only in that mode (`output_of` in [`bench/diff.rs`][benchdiff]); `footprint` is called by its absolute path | Not tested | Only when you start the benchmark yourself; the same `PATH` trust as for `git` | Not defended. Read in the code |

## The network

The network use of Git itself is in T13 and T14.

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T74. gitMedussa's own code reaches the network | Data leaves | No network code in the product; no HTTP, TLS or socket library in the three release dependency trees; GPUI keeps its placeholder HTTP client, which refuses every request (see [What gitMedussa does with your data](data-handling.md)) | By search and by reading; not tested | GPUI beyond `crates/gpui` and the platform crates was not read in full | Defended. Searched |
| T75. GPUI's accessibility support (AccessKit, the library that lets screen readers and other local programs read the window's text) | Window text is exposed to other local programs through the system's accessibility interface | Not switched off (`Application::new_inaccessible` is not used) | Not tested | What it exposes was not examined | Unknown. Not verified |
| T76. Screen capture in GPUI | Code that captures the screen is built in through GPUI | `cargo tree` for the three release targets shows no screen-capture library; the pinned GPUI has no screen-capture feature any more, and no such code was found in its source by name | By `cargo tree` with cargo 1.100.1, as the builds use (2026-12-30), not on the shipped program | Not tested on the shipped program | Defended. Searched |

## Installers and updates

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T77. A tampered installer (A5) | You run something else | Installers are unsigned: the Mac app carries only an ad-hoc signature (`codesign --sign -`, a signature with no named publisher) and is not notarised (scanned and approved by Apple); the Windows programs are unsigned. Each release has a `SHA256SUMS` file made by the same workflow and published in the same place | The release script is tested (`packaging/release/test-release.sh`); the signature state is what [`build-dmg.sh`][builddmg] does | `SHA256SUMS` detects a damaged file, or a different file from another source, not a changed release | Not defended, by decision: releases are unsigned. Read in the code |
| T78. The Mac app's own hardening | Another local program (A4) could change or inspect the running app more easily | The app is signed without Apple's hardened runtime and without the App Sandbox: [`build-dmg.sh`][builddmg] runs `codesign --force --sign - --timestamp=none`, with no `--options runtime` and no entitlements | Not tested | Relevant only to A4 | Not defended. Read in the code |
| T79. An update path | A fake update | There is no update mechanism: no update check, no download | Not applicable | You must check new versions yourself | Not reachable: there is none. Searched |

Details are in [Releases and supply chain](releases-and-supply-chain.md).

## Dependencies and the build

| Threat | What could happen | What the code does | How it is tested | Risk left | Status |
| --- | --- | --- | --- | --- | --- |
| T80. A malicious or vulnerable Rust library (crate) (A6) | Code runs in gitMedussa | `Cargo.lock` is committed and every build uses `--locked`; GPUI's crates come from one fixed commit of its repository, and the two forks it depends on (`async-task` and `font-kit`) from a fixed commit each; gitMedussa patches no crate. From version 0.7.0 `cargo deny` checks advisories, licences and sources of the three released targets on iteration and work branches, on pull requests and weekly ([`deny.yml`](https://github.com/davidbejar/gitmedussa/blob/main/.github/workflows/deny.yml)); GitHub's Dependabot alerts are on and listed none on 2026-12-13 | Not applicable | A pinned crate that is already malicious is not detected; whether Dependabot reads the crates that come from Git commits was not checked | Not defended. Read in the code |
| T81. A GitHub Action moved to new code (A6) | The installer build is changed | The installer build (`package.yml`) and the `check` job of the release use `actions/checkout@v4`, `Swatinem/rust-cache@v2` (not used for release builds) and `actions/upload-artifact@v4` by tag. The `publish` job and the documentation site's workflows pin their actions by commit | Not applicable | A changed tag would run in the release build | Not defended. Read in the code |
| T82. The build machines and tools (A6) | The installer build is changed | GitHub-hosted runners (`xcode-27`, `windows-latest`, `windows-11-arm`, and `ubuntu-latest` for the release's `check` and `publish` jobs, so `SHA256SUMS` is computed there); Rust 1.100.1 installed by `rustup`; Inno Setup and `hdiutil` from the runner image; release builds use no cache | Not applicable | Runner images and Inno Setup are not pinned | Not defended. Read in the code |

## Also looked at

Each of these was looked for in the code, and none is in it. They are listed so a reader knows
they were not forgotten. Each is Searched, not tested.

- **Drag and drop.** No drop handler in `crates/gitmedussa/src`. Folders open only through the
  system's folder dialog, the command line and the settings file.
- **Web addresses and file types.** No URL scheme or file association in
  `packaging/macos/Info.plist.in` or `packaging/windows/gitmedussa.iss`.
- **Links in commit messages.** Not opened. The only call that opens an address is the About card's
  ([`about.rs`][about]).
- **Images from the repository.** The image libraries are in the release builds through GPUI, but
  the product has no image element, so it hands no repository bytes to them.
- **Terminal escape sequences.** `color.*=false` on every command ([`command.rs`][command]), and no
  terminal in the window.
- **The folder given on the command line and the benchmark's `--out` file.** Only someone who
  starts the program can set them: you, or A4.

## Candidates from the earlier open items

The earlier version of this page listed open items with a candidate for each. They are kept here as
candidates for the maintainer; none is decided.

- Arm `credential.helper`, `core.askPass`, `core.editor`, `sequence.editor`, the `difftool` and
  `mergetool` commands, `interactive.diffFilter`, `status.submoduleSummary` and an alias in
  `hostile.rs` (T15, T16, T19 to T21).
- Arm `core.hooksPath`, and `hook.<name>.command` on a Git that has it, in `hostile.rs`, which runs
  every typed run (T18).
- The server-side and maintenance settings (T22) are absent by argument only.
- Test the file history and blame with a submodule (T25); `hostile.rs` sets `diff.submodule=diff`
  without a submodule.
- Consider `-c safe.bareRepository=explicit` on the open command (T27), weighed against opening
  bare repositories on purpose. The second reviewer notes that a `-c` on the command line counts
  as protected configuration for that setting, and that this should be tested.
- Alternates and the files a configuration names (T31, T32) are read by Git. The earlier proposal
  accepts this; the maintainer has not.

## How to check this yourself

The tests named on this page run with the workspace's test suite, which needs Rust and Git
installed. CI runs the same tests on macOS and Windows:

```sh
cargo test --workspace --locked
```

The tests of the Git engine's crate, which include the hostile-repository tests:

```sh
cargo test -p gitmedussa-core --locked
```

The armed tests use a small trap program that cargo builds as an example of `gitmedussa-core`. The
test helper's comment says that `cargo test --test <file>` alone does not rebuild examples, so run
`cargo test -p gitmedussa-core` once first ([`tests/support/mod.rs`][support]). The tests of the
interface crate, among them `bidirectional_controls_are_shown_as_visible_escapes`,
`a_long_line_is_cut_at_the_cap_and_says_how_much_is_missing` and `tests/about.rs`, run with
`cargo test -p gitmedussa --locked` or with the workspace command above. The author of this page
did not run these commands; the third agent's one run of the core crate is described in
[How this model was made](#how-this-model-was-made). To see which libraries a release build includes:

```sh
cargo tree --locked -p gitmedussa --target aarch64-apple-darwin -e normal
```

[run]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs
[command]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs
[commandtests]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command/tests.rs
[pinning]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/pinning.rs
[hostile]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/hostile.rs
[opentests]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/open_tests.rs
[wttraps]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/work_tree_traps.rs
[difftraps]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/diff_traps.rs
[scan]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/only_the_engine_starts_processes.rs
[envtest]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/git_env_isolation.rs
[wtstatus]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/work_tree_status.rs
[support]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/support/mod.rs
[worktree]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/work_tree.rs
[repo]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/repo.rs
[gitmod]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/mod.rs
[locate]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/locate.rs
[stream]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/stream.rs
[silence]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs
[tree]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/tree.rs
[objreader]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs
[disk]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/work_tree/disk.rs
[limit]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/limit.rs
[record]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/record.rs
[refs]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/refs.rs
[commitobj]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/commit_object.rs
[watch]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/mod.rs
[store]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/store.rs
[text]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/text.rs
[display]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/display.rs
[format]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/commit_details/format.rs
[filemenu]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/file_menu.rs
[benchdiff]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/bench/diff.rs
[wiring]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/wiring.rs
[about]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/about.rs
[builddmg]: https://github.com/davidbejar/gitmedussa/blob/main/packaging/macos/build-dmg.sh
