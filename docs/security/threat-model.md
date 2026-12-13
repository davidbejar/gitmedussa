# Threat model

This page sets out what could go wrong when gitMedussa opens a repository or is installed, what
the code does about each case, how that is tested, and what is left open. It is for reviewers,
contributors and careful users.

!!! warning "Status: a proposal, not an accepted model"
    This model was written from the code of version 0.5.1 (`main` at `45fa4897`) by an AI agent
    and reviewed by a second agent. It is not an external audit. The maintainer has not signed it
    off: it is a proposal for the maintainer to accept, change or reject in the security pass that
    the [roadmap](../project/roadmap.md) plans at the end of milestone 1. It replaces nothing yet:
    the earlier proposal in the [architecture decisions](../architecture/decisions.md) (section
    "PROPOSAL, for the maintainer: threat model for reading a repository") stays the recorded one.
    That earlier text lists the Git runs as of iteration 3 and does not name the file history,
    `merge-base --is-ancestor` and blame runs added in iteration 5; this page covers them.

## How to read the tables

Each threat has one row: the vector, what could happen, what the code does, how it is tested, what
risk is left, and a status.

| Status | Meaning |
| --- | --- |
| Mitigated and tested | The code defends it, and a test in the repository asserts that defence. |
| Mitigated, not tested | The code defends it, or no Git command the application runs can reach it, as read in the code. No test asserts it. |
| Not mitigated | The code does not defend it. Some of these are accepted in the earlier proposal; none is accepted by the maintainer. |
| Unknown | Not established either way. |

"Tested" means a test exists in the repository and asserts the point. The author of this page read
the main hostile-repository tests in full (`git/run/hostile.rs`, `tests/work_tree_traps.rs`,
`tests/git_env_isolation.rs`) and some others; for the rest, the test's name and the code it
covers were checked, not every line of the test. None was run for this page. CI runs them on GitHub's macOS and Windows runners with the Git
installed there; the maintainer runs them on a Mac with Git 2.54. gitMedussa accepts Git 2.31.0 and
newer, and no test has run on Git 2.31.0. Some tests run on Unix only; the rows say so.

Sources are linked to the files on `main`; a test is named so it can be found in that file.

## Scope and assets

**In scope.** gitMedussa 0.5.1 on macOS (Apple Silicon) and Windows (x64, ARM64): opening a
repository, reading it with Git, reading its working files, drawing what it finds, the settings
file, the installers and how they are built and published.

**Out of scope.** The Git program itself, the operating system, GPUI's own code beyond the points
named below, and anything the application does not do in 0.5.1 (it writes nothing to a
repository and uses no network).

**Assets**, the things worth protecting:

1. **Your computer**: no program a repository names should run.
2. **Your repositories**: none should change because you looked at it.
3. **Your files outside the repository**: gitMedussa should not read them on a repository's
   behalf, beyond what Git itself reads.
4. **Your credentials and network**: nothing should be sent anywhere.
5. **What you see**: names, messages and diffs should not mislead you about what is in the
   repository.
6. **The application's availability**: a repository should not be able to make it unusable.
7. **The program you install**: it should be the one built from the published source.

## Trust boundaries

```mermaid
flowchart LR
    user(["You"])
    subgraph pc ["Your computer"]
        app["gitMedussa process"]
        git["Git child processes"]
        gitbin["The git program found on PATH"]
        repo[("Repository on disk: UNTRUSTED input")]
        settings[("Settings folder")]
        sys["Operating system: window, clipboard, browser, accessibility"]
    end
    net(("Network"))

    user -->|"clicks and keys"| app
    app -->|"fixed command lines, cleaned environment"| git
    gitbin -.->|"is started as"| git
    git -->|"reads config, refs, objects, working files"| repo
    app -->|"reads working files and state files"| repo
    git -->|"output on a pipe"| app
    app -->|"reads and writes settings.txt"| settings
    app -->|"draws, copies text, opens the About link"| sys
    sys -->|"About link only, in your browser"| net
    git -.->|"blocked: no transport allowed"| net
```

The boundary that matters most is the repository: everything in it is treated as untrusted input,
to Git and to gitMedussa. The `git` program, the operating system and your own environment are
trusted. The settings folder is trusted as yours.

## Attackers

**Considered:**

| Attacker | What they control | Example |
| --- | --- | --- |
| A1. Committed content | What a clone gives you: tracked files, `.gitattributes`, `.gitmodules`, file names, branch and tag names, commit messages, author names | You clone a public repository and open it |
| A2. A whole Git folder | Everything A1 has, plus the repository's own `config`, hooks folder, `info/attributes`, `objects/info/alternates`, packed refs | You unpack an archive or open a shared folder that someone else prepared |
| A3. A hostile file or commit in a repository you trust | Content only, like A1, inside a project you work on | A contributor's commit with a crafted file name or message |
| A4. A local process or user with access to your files | Your settings folder, your environment, your `PATH`, files while they are read | Malware running as you, or another account with write access to a shared folder |
| A5. A tampered download | The installer file you run | A changed file on a mirror, or a changed release |
| A6. A compromised dependency or build | A Rust crate, GPUI, a GitHub Action, a runner image | A malicious crate version or action tag |

Most rows about Git configuration need A2. A1 can become A2 in one case: a clone can carry a
folder laid out as a bare repository, and if you open that folder Git reads its `config` (see
[Repository location and ownership](#repository-location-and-ownership)).

`safe.directory` helps only against a repository owned by another user account. A repository you
cloned or unpacked yourself is owned by you, so Git's ownership check does not apply to it.

**Not considered:** someone who controls the `git` program or your operating system; someone with
administrator rights; physical access; a compromised GitHub account of the maintainer (that is A6
in effect, and nothing in the release process would stop it); side channels.

## Git configuration that runs programs

Git can start programs named in configuration. gitMedussa's answer is in three layers:

1. **Only fixed command lines.** Every Git run is one of the typed runs in [`git/run.rs`][run];
   nothing else in the program can build a Git command
   ([pinning test][pinning]: `every_typed_run_has_exactly_the_pinned_command_line_and_environment`;
   [process scan][scan]: `only_the_engine_command_file_starts_a_process`).
2. **Overrides on every run.** `--no-pager`, `-c core.fsmonitor=`, `-c log.showSignature=false`,
   `-c protocol.allow=never` and others, from `GLOBAL_ARGS` in [`git/run/command.rs`][command].
   A `-c` on the command line beats every configuration file.
3. **Overrides per run.** `--no-ext-diff --no-textconv --submodule=short` after `log` and
   `diff-tree` (`DIFF_SAFE`), `--no-textconv` on `blame`, and every filter driver switched off for
   the runs that read working files ([`git/run.rs`][run], [`git/work_tree.rs`][worktree]).

The main test arms a repository with a trap program for fifteen of these settings, runs every
typed run against it, and asserts that no trap fires and no file under the test folder changes:
`no_typed_run_starts_a_program_or_writes_whatever_the_data` in [`git/run/hostile.rs`][hostile].
Before that, it shows plain Git firing only some of the traps: the external diff
(`diff.external`, `diff.<driver>.command`), the text conversion (for `log -p` and for `blame`), the
process filter, one clean filter, `gpg.program` and `core.fsmonitor`. For the other armed settings
the test proves only that nothing started, which would also be true of a trap that can never fire.
The file's own header says more than its code does; the rows below say which is which. The working-file reads have a second armed test:
`no_read_starts_a_program_or_changes_anything_under_git` in
[`tests/work_tree_traps.rs`][wttraps].

**How the list below was made.** The keys come from `git help --config` and the `git-config`
manual of Git 2.54.0 (Apple Git-157), the Git on the machine where this page was written, searched
for keys that name a command, program, helper, hook, editor, tool, driver or shell. Only that
documentation was checked, not Git's source, and not the documentation of other Git versions.

| Vector (keys) | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| Pager: `core.pager`, `pager.<cmd>`, `GIT_PAGER`, `PAGER` | A program runs when Git prints | `--no-pager` on every run; `PAGER` and every `GIT_*` variable removed; output goes to a pipe, never a terminal ([`command.rs`][command]) | The pinning test asserts `--no-pager` on every run. `core.pager`, `pager.log` and `pager.status` are armed in [`hostile.rs`][hostile], but a pager starts only on a terminal, so that trap cannot fire even for plain Git | None known | Mitigated and tested |
| External diff: `diff.external`, `diff.<driver>.command`, `GIT_EXTERNAL_DIFF` | A program runs when Git compares files | `--no-ext-diff` on every `log` and `diff-tree`; no `git diff` run exists; the variable is removed | Armed and shown firing for plain Git in [`hostile.rs`][hostile]; [`tests/diff_traps.rs`][difftraps] (`the_changed_files_never_run_an_external_diff_or_textconv`, `the_history_and_the_stashes_never_run_one_either`) | None known | Mitigated and tested |
| Text conversion: `diff.<driver>.textconv`, `diff.<driver>.cachetextconv` | A program runs; a cache note is written | `--no-textconv` on `log`, `diff-tree` and `blame`; `cat-file` is never asked for `--textconv` | Armed and shown firing for plain `log -p` and `blame` in [`hostile.rs`][hostile]; [`tests/diff_traps.rs`][difftraps] | None known | Mitigated and tested |
| Filters: `filter.<driver>.clean`, `.smudge`, `.process`, `.required` (Git LFS is one) | A program runs when Git reads a working file | For `status`, `ls-files` and the blame of a file on disk, every driver the configuration defines gets `clean`, `smudge` and `process` emptied and `required=false` through `GIT_CONFIG_COUNT` (`neutralising_env` in [`git/work_tree.rs`][worktree]). Too many drivers, or a name too long for the 16 KiB budget, refuses the run instead In [`work_tree_traps.rs`][wttraps] plain Git is first shown firing every filter trap (clean, smudge, process, and drivers from an included file, `info/attributes` and `core.attributesFile`, also in a submodule), then the reads fire none. In [`hostile.rs`][hostile] the process filter and one clean filter are shown firing (the process filter also for the blame of a file on disk); the other clean filter and the smudge filter are armed but not shown firing; `too_many_drivers_fail_closed` and `a_driver_name_too_long_fails_closed_and_says_so` in [`git/work_tree.rs`][worktree] | A driver added between the configuration read and the run (next row) | Mitigated and tested |
| Filter added during a read | A2 or A4 writes a new filter driver into the configuration after gitMedussa read it and before Git runs | Nothing: the configuration is read once per run | Not tested | A program can run if the repository changes at that moment | Not mitigated |
| File-system monitor: `core.fsmonitor`, `core.fsmonitorHookVersion`, `core.useBuiltinFSMonitor` | A hook program or daemon starts when Git reads the index | `-c core.fsmonitor=` (empty means none in every Git version) on every run; `core.useBuiltinFSMonitor=false` for working-file runs | Armed and shown firing in [`hostile.rs`][hostile] and [`work_tree_traps.rs`][wttraps], also for a submodule | None known | Mitigated and tested |
| Signature programs: `gpg.program`, `gpg.<format>.program` | A program runs to verify a signed commit | `-c log.showSignature=false`; no format asks for `%G` or `%(signature)`; no `--show-signature` | `gpg.program` armed on a signed commit and shown firing in [`hostile.rs`][hostile]; `gpg.ssh.program` and `gpg.x509.program` armed there but not shown firing; `a_repository_cannot_make_git_log_run_its_signature_program` in [`open_tests.rs`][opentests] | None known | Mitigated and tested (`gpg.program`) |
| Signing key command: `gpg.ssh.defaultKeyCommand` | A program runs when Git signs | No run signs anything | Not tested | None known | Mitigated, not tested |
| Format aliases: `pretty.<name>`, `format.pretty` | A format the repository chose asks for signature checks | Every `--format` contains `%`, so Git reads it as a format of its own and never looks up an alias | The pinning test asserts every run's exact format. `pretty.evil` (asking for `%G?`) and `format.pretty=evil` are armed in [`hostile.rs`][hostile], but together with `log.showSignature=true`, so the control cannot show which of the two would fire | None known | Mitigated and tested (by the pinned command lines) |
| Merge driver: `merge.<driver>.driver` | A program runs during a merge or `--remerge-diff` | No run merges; no `--remerge-diff` | Armed in [`hostile.rs`][hostile] through `.gitattributes`, but never shown firing: no run merges, so the test proves only that nothing started | None known | Mitigated, not tested |
| Transport: `core.sshCommand`, `ssh.variant`, `core.gitProxy`, `remote.<name>.uploadpack`, `remote.<name>.receivepack`, `remote.<name>.vcs` (remote helpers), `url.<base>.insteadOf`, `http.proxy`, `remote.<name>.proxy`, `protocol.<name>.allow` | A program runs or the network is used | No run fetches, pushes or clones. `-c protocol.allow=never`, `GIT_ALLOW_PROTOCOL=none` (which beats a repository's `protocol.<name>.allow`) and `GIT_NO_LAZY_FETCH=1` on every run | `a_partial_clone_does_not_fetch_missing_objects` and `a_partial_clone_that_allows_its_own_protocol_still_does_not_fetch` in [`open_tests.rs`][opentests] show that no fetch happens. `core.sshCommand`, `remote.origin.uploadpack` and a remote named `--upload-pack=x` are armed in [`hostile.rs`][hostile], but no run fetches, so those traps cannot fire and prove little. The other keys are not armed | `GIT_NO_LAZY_FETCH` needs Git 2.45; on older Git the protocol settings stop the fetch, tried on Git 2.54 only | Mitigated and tested |
| Credentials: `credential.helper`, `credential.<url>.*`, `core.askPass`, `GIT_ASKPASS`, `SSH_ASKPASS` | A helper program runs, or a password prompt appears | No transport is reachable, so Git never asks for a credential; `GIT_TERMINAL_PROMPT=0`; `GIT_ASKPASS` (as a `GIT_*` variable) and `SSH_ASKPASS` removed | The variables' removal: `inherited_git_variables_and_program_names_do_not_reach_git` in [`tests/git_env_isolation.rs`][envtest]. No credential-helper trap is armed in any test | None known | Mitigated, not tested |
| Editors: `core.editor`, `sequence.editor`, `GIT_EDITOR`, `EDITOR`, `VISUAL` | An editor program runs | No run opens an editor; the variables are removed | Variables: [`git_env_isolation.rs`][envtest]. The configuration keys are not armed | None known | Mitigated, not tested |
| Hooks: the `hooks` folder, `core.hooksPath`, and `hook.<name>.command` (configuration-defined hooks in recent Git) | A hook program runs on an event such as an index write (`post-index-change`), a ref update (`reference-transaction`), a checkout or a commit | No run writes the index, a ref or the work tree, so no event that runs a hook happens; `GIT_OPTIONAL_LOCKS=0` stops the index refresh that `status` would otherwise write | `core.hooksPath` with `post-index-change`, `reference-transaction` and `post-checkout` hooks (and a submodule's own `post-index-change`) is armed in [`work_tree_traps.rs`][wttraps], and plain Git is first shown firing it, for these reads only: status, the staged, unstaged and untracked diffs, the untracked listing and the stash reads. For the ignored-folder status, the blame of a file on disk, the history, the refs, the file history and the other runs, no hook is armed anywhere; [`hostile.rs`][hostile] asserts only that no file changes on a repository with stale index data, which shows that no write happened (and `post-index-change` runs only on an index write), not that no hook ran. `hook.<name>.command` is armed nowhere | A Git version that runs a hook on an event the reads do cause would not be caught for most runs | Mitigated and tested for the working-file reads; Mitigated, not tested for the other runs |
| Aliases: `alias.*` | A shell command runs in place of a Git command | Git's documentation says aliases that hide existing Git commands are ignored, and every run names a built-in command | Not tested | None known | Mitigated, not tested |
| Submodule summary: `status.submoduleSummary` | `status` starts a `git submodule summary` child | Git's documentation enables the summary for the long format only; the runs use `--porcelain=v2` | Not armed | None known | Mitigated, not tested |
| Commands gitMedussa never runs: `diff.tool`, `difftool.<tool>.cmd`, `merge.tool`, `mergetool.<tool>.cmd`, `interactive.diffFilter`, `guitool.<name>.cmd`, `browser.<tool>.cmd`, `help.browser`, `web.browser`, `instaweb.browser`, `man.<tool>.cmd`, `sendemail.*Cmd`, `trailer.<key>.cmd` and `.command`, `tar.<format>.command`, `submodule.<name>.update` with `!command`, `gitcvs.dbDriver`, `gc.recentObjectsHook` | A program runs | Each is read only by a Git command that is not among the typed runs (difftool, mergetool, `add -p`, gui, help, instaweb, send-email, interpret-trailers, archive, submodule update, cvsserver, gc and repack) | The pinning test shows which commands exist; no trap is armed for these keys | None known | Mitigated, not tested |
| Server side and maintenance: `core.alternateRefsCommand`, `uploadpack.packObjectsHook`, `gc.auto`, `maintenance.auto` | A program runs, or automatic maintenance rewrites the repository | These are read by fetch, receive-pack, upload-pack and by the commands that run automatic maintenance after a write; none is run. `uploadpack.packObjectsHook` is also ignored by Git in a repository's own configuration | Not tested | None known | Mitigated, not tested |

## Hooks, attributes and filters from committed content

A1 controls `.gitattributes`, which can select a filter, a text conversion or a merge driver, but
cannot define the program: that needs configuration (A2, or your own global configuration). The
rows above cover both halves. Attributes are read by Git and by gitMedussa's own `check-attr` run;
reading attributes runs nothing ([`hostile.rs`][hostile] runs `check-attr` on the armed repository).

## Submodules

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| A submodule's own configuration runs a diff program or filter when the superproject is read | A program runs inside the submodule | `--submodule=short` on `log` and `diff-tree` keeps Git from running a child diff in the submodule; `--ignore-submodules=dirty` on `status` keeps Git from running `status` inside it | `the_changed_files_never_let_a_submodule_run_its_external_diff` in [`diff_traps.rs`][difftraps]; [`work_tree_traps.rs`][wttraps] arms a submodule with filters, an included filter, `core.fsmonitor` and `core.hooksPath`. [`hostile.rs`][hostile] sets `diff.submodule=diff` but its repository has no submodule, so that setting proves nothing there | The file history and blame runs are not tested with a submodule | Mitigated and tested |

## Repository location and ownership

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| A repository owned by another user account (A4, shared folder) | Its configuration is trusted | The open runs Git's own repository discovery with the ownership check active; a refused repository is never opened and the user is told why. Later runs pass `--git-dir`, which skips the check, so the check at open is the only one ([`git/run.rs`][run], `in_repository`) | `a_repository_owned_by_someone_else_is_dubious_ownership_not_not_a_repository` in [`git/repo.rs`][repo] | Does not help with repositories you own | Mitigated and tested |
| A bare repository inside a clone (A1 becomes A2) | Opening that folder, or a folder inside it, makes Git read a configuration the clone supplied | Nothing specific: Git's discovery finds it; the overrides above still apply. gitMedussa does not set `safe.bareRepository` | Not tested | You get the A2 case from a plain clone. Git's own `safe.bareRepository=explicit`, set in your global configuration, makes Git refuse such a folder | Not mitigated |
| `core.worktree` pointing elsewhere | Reads go to another folder or another repository | The work tree Git reports is pinned with `--work-tree` on every run; working files are read only when the opened folder is inside that work tree and it claims this Git folder (`readable_work_tree`) | `a_core_worktree_inside_another_repository_does_not_redirect_the_reads` and the related tests in [`open_tests.rs`][opentests] | A folder above the opened one is read when `core.worktree` names it and that folder holds a `.git` naming this Git folder | Mitigated and tested, with the residual case Not mitigated |
| Alternates: `objects/info/alternates` | Git reads objects from another folder the repository names, and gitMedussa can show them | Nothing: Git reads them; this is reading, not running | Not tested | A repository can make objects from another repository on your disk appear in the view, if it knows the path. Nothing leaves your computer | Not mitigated |
| Files a configuration names: `include.path`, `includeIf`, `core.attributesFile`, `core.excludesFile`, `mailmap.file`, `mailmap.blob`, `blame.ignoreRevsFile` | Git reads a file outside the repository | Git reads them; none runs a program. `--no-ignore-revs-file` clears the blame list; `log.mailmap=false` for the history | `the_ignore_case_read_runs_nothing_a_value_names` in [`hostile.rs`][hostile] (an included file outside the repository); [`work_tree_traps.rs`][wttraps] (an included `core.attributesFile`) | The content changes what is shown (attributes, ignored files, names in blame), not what runs | Not mitigated (reading is allowed) |
| SHA-256 repositories | Misread object ids | Refused at open | `a_sha256_repository_is_unsupported` in [`open_tests.rs`][opentests] | None | Mitigated and tested |

## Names and paths on Git command lines

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| A branch, tag or remote named like an option (`--output=x`, `-t`, `--upload-pack=x`) | Git reads the name as an option and writes a file or runs a program | Object ids are hex by construction; a ref name is checked like `git check-ref-format`, never starts with `-`, and on the command line starts with `refs/heads/` or follows `--` | All these names armed in [`hostile.rs`][hostile]; `a_batch_is_refused_when_empty_past_its_bounds_or_outside_the_branch_folders` and `the_names_of_a_batch_follow_the_end_of_the_options_in_order` in [`pinning.rs`][pinning] | None known | Mitigated and tested |
| A file name that starts with `-`, holds a line feed, or looks like a pattern or pathspec magic (`[a].txt`, `:(glob)x`, `:!x`) | Git reads it as an option or a pattern and acts on other files | Paths follow `--`, with `--literal-pathspecs`, or go through standard input | [`hostile.rs`][hostile]; `a_path_is_never_a_pattern` (the magic names on Unix only). The line-feed name is created on Unix only | None known | Mitigated and tested |
| A path for file history or blame that is not one file name (empty part, `.`, `..`, NUL; on Windows `\`, `:` or not UTF-8) | Git is asked about another file | Refused before any process starts (`blame_path_refusal`, `log_path_arg` in [`git/run.rs`][run]) | `a_blame_path_that_is_not_one_file_name_is_refused` and `a_backslash_and_a_colon_are_not_part_of_a_name_on_windows_only` in [`pinning.rs`][pinning] | None known | Mitigated and tested |

## Working files read by gitMedussa itself

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| A tracked path through a symbolic link, a junction or `..` | gitMedussa reads and shows a file outside the repository | Paths are joined part by part and refused if a part is empty, `.` or `..`; every folder on the way must be a real folder; the last part is opened with `O_NOFOLLOW` on macOS and `FILE_FLAG_OPEN_REPARSE_POINT` on Windows, and must be a regular file ([`work_tree/disk.rs`][disk]) | `paths_that_leave_the_work_tree_are_refused`; `symlinks_are_never_followed` (Unix only) | Windows junctions are not covered by a test. A folder in the middle of the path swapped for a link between the check and the open is not defended | Mitigated and tested (Unix); the swap is Not mitigated |
| A named pipe or device in place of a file | The read blocks for ever | Only regular files are opened, with `O_NONBLOCK` on macOS | `a_named_pipe_is_never_opened` (Unix only) | None known | Mitigated and tested |
| A file that is huge or keeps growing | Memory runs out | Reads stop at a cap | `a_read_stops_one_byte_past_the_cap`, `a_file_that_grows_while_it_is_read_is_cut_at_the_cap` | None known | Mitigated and tested |

## Text shown in the interface

gitMedussa draws all text itself with GPUI. There is no terminal in the window, so terminal escape
sequences in a message or a file name are not interpreted as commands. What is drawn differs by
place:

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| Control characters and bidirectional controls (for example U+202E) in diff lines and the file view | Code reads differently from how it is stored | Control characters are drawn as their visible pictures; the twelve bidirectional control characters are drawn as `<U+202E>` and so on ([`diff/display.rs`][display]) | `bidirectional_controls_are_shown_as_visible_escapes` | Zero-width characters (U+200B, U+2060) are drawn as they are; the test asserts it | Mitigated and tested; invisible characters Not mitigated |
| The same characters in commit subjects and messages, author names, branch and tag names, file names in the lists, stash messages, the blame gutter | A name or message displays as something else (for example a reversed file extension) | Decoded as UTF-8, invalid bytes replaced (for example `lossy` in [`commit_details/format.rs`][format]); no escaping of bidirectional or invisible characters was found for these places | Not tested | Spoofed names and messages | Not mitigated |
| How GPUI orders right-to-left and bidirectional text | Unknown display order | Not examined | Not tested | | Unknown |
| "Copy file path" on a file whose name holds a line feed or control characters | Pasting the copied path into a terminal could run a command | The path is copied as it is when it is valid UTF-8 (`text_of` in [`shell/file_menu.rs`][filemenu]); a path that is not UTF-8 cannot be copied | Not tested | Depends on the terminal you paste into | Not mitigated |

## Resource exhaustion

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| Huge files and diffs | Memory and time run out | A diff over 20,000 lines or 5 MiB is not loaded until you ask; "Load anyway" is refused above 500,000 lines in total or 1 GiB a side ([`diff/limit.rs`][limit], `details/file.rs`) | `defaults_are_20000_lines_and_5_mib` and the other tests in [`diff/limit.rs`][limit] | After "Load anyway", up to about 1 GiB a side may be held | Mitigated and tested |
| Long lines (a minified file) | The text system slows down | At most 4,096 bytes of a line are drawn, with a marker ([`diff/display.rs`][display]); word-level marks stop at 4,096 bytes or 1,024 words | `a_long_line_is_cut_at_the_cap_and_says_how_much_is_missing` | None known | Mitigated and tested |
| Huge commit fields | Memory | Author names and emails cut at 1 KiB, subjects at 2 KiB ([`load/record.rs`][record]); a commit read is capped at 256 KiB and its message at 64 KiB ([`commit_object.rs`][commitobj]) | `a_huge_author_name_and_subject_are_cut_not_refused`, `a_very_long_message_is_cut_and_flagged_on_a_character_boundary` | None known | Mitigated and tested |
| Enormous histories | Memory and time | The history is streamed; the design and the benchmark target about 100,000 commits and a few hundred branches | Benchmark on the maintainer's Mac only | Beyond that scale, not measured | Unknown |
| Many refs, a huge configuration, many remotes | Memory | These runs (`Refs`, `Remotes`, `Attributes`, the configuration reads, `IndexSizes`, the stash list) collect Git's whole output in memory: there is no cap on Git's output in general (`Repository::run` in [`git/run.rs`][run]) | Not tested | A repository with millions of refs is read whole | Not mitigated |
| A commit that changes a very large number of files | Memory | The changed-files list of a commit is streamed with a 1 MiB cap per field but no cap on the number of files; stash lists are capped at 1,000 files | Not tested | Memory grows with the file count | Not mitigated |
| Compressed objects that expand hugely | Memory | Git decompresses; gitMedussa asks for an object's size first and does not read an object over the cap the caller gives ([`git/object_reader.rs`][objreader]) | Not looked for | Git's own memory use is outside gitMedussa | Mitigated, not tested |
| Git's error output | Memory | 16 KiB of each run's error output is kept, the rest discarded ([`git/stream.rs`][stream]) | `megabytes_on_stderr_do_not_block_a_run` in [`command/tests.rs`][commandtests] | None known | Mitigated and tested |
| A Git run that stops answering | The view hangs | A run counts as silent while its reader waits and no output comes. A run you started is asked about after 30 s of silence ("Keep waiting" or "Stop"); a run started by an automatic refresh is stopped by itself after 45 s. Stopping kills the process group (macOS) or job object (Windows), so children die too ([`git/silence.rs`][silence], [`git/tree.rs`][tree]). A run that keeps producing output is never stopped this way | `dropping_a_stream_also_kills_what_git_started` in [`command/tests.rs`][commandtests] and the tests in `git/run/silence_tests.rs` | A process that cannot be killed is given up after 30 s and stays until exit on macOS | Mitigated and tested |
| A storm of file changes | Constant refreshing | The watcher keeps no event queue: changes are merged into a few classes, so its memory stays bounded; refreshes wait for a quiet moment ([`watch/mod.rs`][watch]) | The watcher has tests (`tests/watch_*.rs`); none was found that floods it with changes | A refresh still runs for each quiet moment | Mitigated, not tested |

## Parser robustness

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| Malformed or unexpected Git output | A crash or a wrong view | Parsers return "unreadable output" errors instead of panicking; the release build aborts on any panic (`panic = "abort"`), so a parser panic would end the program, nothing more | Hand-written malformed cases, for example `garbage_is_unreadable_output_not_a_panic` in [`load/record.rs`][record] and `a_git_that_prints_garbage_is_malformed_output` in `tests/git_start.rs`. No fuzzing tool is used on the Git output parsers | Inputs no one wrote a test for | Mitigated and tested (by examples only) |
| Text that is not UTF-8 | A crash or garbled text | `-c i18n.logOutputEncoding=UTF-8` asks Git for UTF-8 messages; other bytes are decoded with replacement characters; on Windows a path that is not UTF-8 is refused for file history and blame | `commit_messages_come_out_as_utf8_whatever_the_repository_says` in [`open_tests.rs`][opentests] | None known | Mitigated and tested |
| `unsafe` code | Memory errors | Used for the operating-system calls of the file watcher (`watch/macos.rs`, `watch/windows.rs`), the process tree (`git/tree.rs`), `git/repo.rs` and the Windows title bar | Covered by the ordinary tests only | Not reviewed for this page | Unknown |

## The settings file as input

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| A damaged, huge, binary or hostile `settings.txt` (A4) | A crash, a lost file | Files over 1 MiB, not text or without the header are moved aside, never overwritten; unknown and damaged lines are skipped; a link in place of the file is moved, its target untouched ([`settings/store.rs`][store]) | `fixed_seed_fuzz_never_panics_and_what_is_read_writes_back` in [`settings/text.rs`][text]; the backup tests in [`settings/store.rs`][store] | None known | Mitigated and tested |
| A settings file that names a folder of the attacker's choice as a tab (A4) | gitMedussa opens that folder at the next start and runs Git on it | Nothing specific: the protections above apply to that repository | Not tested | An attacker who can write your settings folder can already do more as you | Not mitigated (outside this model's defences) |

## Environment inherited by Git

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| `GIT_*` variables in the environment gitMedussa was started from (`GIT_DIR`, `GIT_EXEC_PATH`, `GIT_CONFIG_*`, `GIT_SSH*`, `GIT_TRACE2*` and others) | Runs are redirected to another repository or reconfigured | Every variable whose name starts with `GIT_`, in any case, is removed, and so are `LANGUAGE`, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS` (`is_scrubbed` in [`command.rs`][command]) | [`git_env_isolation.rs`][envtest]; `git_variables_and_program_names_are_scrubbed_in_any_case` in [`command/tests.rs`][commandtests] | A variable whose name is not valid Unicode is not removed; Git's own names are ASCII | Mitigated and tested |
| Variables kept on purpose: `HOME`, `XDG_CONFIG_HOME`, `USERPROFILE`, `APPDATA`, `PATH`, the temporary folder, loader variables (`DYLD_*`, `LD_PRELOAD`), proxy variables | They change what Git loads or reads | Kept: they are your own setup, which your Git reads too (decided by the maintainer on 2026-12-08) | Not applicable | Someone who controls your environment (A4) controls Git | Not mitigated (by decision) |
| Your global and system Git configuration | It names programs Git then runs | Your configuration is read as Git always reads it; the `-c` overrides above beat it too. A `GIT_CONFIG_GLOBAL` redirection is ignored, because all `GIT_*` variables go | Not separately tested | Trace settings (`trace2.*`) in your configuration still make Git write trace files; Git ignores them in a repository's configuration | Mitigated and tested (overrides), otherwise trusted |

## Which `git` runs

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| A `git` program inside the repository or the current folder | A repository supplies the program that runs | The first `git` in the absolute folders of `PATH` is used; relative and empty entries are skipped; on Windows, if none, Git for Windows' install folders. The absolute path is found once and reused; there is no setting for another path ([`git/locate.rs`][locate]) | `relative_and_empty_path_entries_are_skipped`, `the_first_folder_on_path_with_git_wins` and the others in [`git/locate.rs`][locate] | None known | Mitigated and tested |
| A malicious `git` earlier on your `PATH` (A4) | Any program runs as Git | Nothing: your `PATH` is trusted | Not applicable | Out of scope | Not mitigated |
| On macOS, the app started from the Finder has the short system `PATH` | It uses Apple's `/usr/bin/git`, not one you installed with Homebrew | As designed | Not applicable | You may run an older Git than you expect | Not mitigated (by design) |
| On Windows, Git runs start in the repository's work tree | A Git that looked for a helper program in the current folder would find one planted there | gitMedussa starts Git by its absolute path; no run is expected to start a helper | Not tested on Windows | Depends on the installed Git for Windows | Unknown |
| The benchmark mode, started by you with `--bench`, runs `ps` by its bare name | A `ps` earlier on `PATH` runs | Only in that mode (`output_of` in [`bench/diff.rs`][benchdiff]); `footprint` is called by its absolute path | Not tested | Only when you start the benchmark yourself | Not mitigated |

## The network

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| Git reaches the network (fetch, lazy fetch, remote helper) | Data leaves; a credential prompt | See the transport row above | See above | Git older than 2.45 relies on the protocol settings alone | Mitigated and tested |
| gitMedussa's own code reaches the network | Data leaves | No network code in the product; no HTTP, TLS or socket crate in the three release dependency trees; GPUI keeps its placeholder HTTP client, which refuses every request (see [What gitMedussa does with your data](data-handling.md)) | By search and by reading; not tested | GPUI's behaviour beyond `crates/gpui` and the platform crates was not read in full | Mitigated, not tested |
| GPUI's accessibility support (AccessKit) | Window text is exposed to other local programs through the system's accessibility interface | Not switched off (`Application::new_inaccessible` is not used) | Not tested | What it exposes was not examined | Unknown |
| Screen capture in GPUI | GPUI's optional screen-capture feature is built in | `cargo tree` for the three release targets shows no screen-capture crate; GPUI's `screen-capture` feature is not enabled | By `cargo tree` on cargo 1.99.1 (the builds use 1.100.1), not on the shipped binary | None known | Mitigated, not tested |

## Installers and updates

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| A tampered installer (A5) | You run something else | Installers are unsigned: the Mac app carries only an ad-hoc signature (`codesign --sign -`), and is not notarised; the Windows programs are unsigned. Each release has a `SHA256SUMS` file made by the same workflow and published in the same place | The release script is tested (`packaging/release/test-release.sh`); the signature state is what `build-dmg.sh` does | `SHA256SUMS` detects a damaged or swapped file from another source, not a changed release | Not mitigated (by decision: releases are unsigned) |
| An update path | A fake update | There is no update mechanism: no update check, no download | Not applicable | You must check new versions yourself | Mitigated, not tested (nothing to attack) |

Details are in [Releases and supply chain](releases-and-supply-chain.md).

## Dependencies and the build

| Vector | What could happen | What the code does | How it is tested | Residual risk | Status |
| --- | --- | --- | --- | --- | --- |
| A malicious or vulnerable Rust crate (A6) | Code runs in the application | `Cargo.lock` is committed and every build uses `--locked`; GPUI and its Zed crates come from one fixed commit; two crates are patched to fixed commits. No `cargo-audit`, `cargo-deny` or `cargo-vet` runs; GitHub's Dependabot alerts are on and listed none on 2026-12-13 | Not applicable | A pinned crate that is already malicious is not detected; whether Dependabot reads the crates that come from Git commits was not checked | Not mitigated |
| A GitHub Action moved to new code (A6) | The installer build is changed | Only the publishing job and the documentation workflows pin actions by commit; the workflow that builds the installers uses `actions/checkout@v4`, `Swatinem/rust-cache@v2` (not used for release builds) and `actions/upload-artifact@v4` by tag | Not applicable | A changed tag would run in the release build | Not mitigated |
| The build machines and tools (A6) | The installer build is changed | GitHub-hosted runners (`xcode-27`, `windows-latest`, `windows-11-arm`); Rust 1.100.1 installed by `rustup`; Inno Setup and `hdiutil` from the runner image; release builds use no cache | Not applicable | Runner images and Inno Setup are not pinned | Not mitigated |

## Open items

Everything above that is Not tested, Not mitigated or Unknown, as a list the maintainer can turn
into work. None of these is decided; each is a candidate.

1. **Credential helpers, editors and the tool keys** are not armed in any test. Arm `credential.helper`, `core.askPass`, `core.editor`, `sequence.editor`, `difftool`/`mergetool` commands, `interactive.diffFilter`, `status.submoduleSummary` and an alias in `hostile.rs`.
2. **Hooks for the non-working-file runs.** Arm `core.hooksPath` (and `hook.<name>.command` on a Git that has it) in `hostile.rs`, which runs every typed run.
3. **Server-side and maintenance keys** (`core.alternateRefsCommand`, `uploadpack.packObjectsHook`, `gc.auto`, `maintenance.auto`) are absent by argument only.
4. **Submodules for the file history and blame runs** are not tested; `hostile.rs` sets `diff.submodule=diff` without a submodule.
5. **The filter race** (a driver added between the configuration read and the run) is not defended.
6. **The `core.worktree` residual case** stands.
7. **A bare repository inside a clone.** Consider `-c safe.bareRepository=explicit` on the open run, weighed against opening bare repositories on purpose.
8. **Alternates and configuration-named files** are read by Git; accepted in the earlier proposal, not by the maintainer.
9. **Displayed text.** Bidirectional and invisible characters are not escaped in commit messages, author names, ref names, file names, stash messages and the blame gutter; zero-width characters are drawn as they are in diffs too. GPUI's bidirectional ordering is not examined.
10. **"Copy file path"** copies line feeds and control characters as they are.
11. **Output size.** No general cap on Git's output: refs, configuration and other whole-output runs, and the changed-files list of a commit.
12. **Histories beyond the benchmark scale** are not measured.
13. **No fuzzing** of the Git output parsers; the settings parser has one fixed-seed random test.
14. **`unsafe` code** in the watcher, the process tree and the title bar was not reviewed for this model.
15. **Windows**: junctions in working-file reads, and Git's helper lookup in the work tree, are not tested on Windows.
16. **Git versions**: the tests have not run on Git 2.31.0, the oldest Git gitMedussa accepts; protections that depend on newer Git (`GIT_NO_LAZY_FETCH`, 2.45) are weaker there.
17. **AccessKit**: what GPUI's accessibility support exposes is not examined.
18. **Benchmark mode**: `ps` is found by `PATH` in the shipped program's benchmark mode.
19. **Supply chain**: actions pinned by tag in the installer build, unpinned runner images and Inno Setup, no dependency audit tool, unsigned installers. See [Releases and supply chain](releases-and-supply-chain.md).
20. **Network claims** rest on reading and `cargo tree`, not on watching the installed application's traffic.

## How to check this yourself

The tests named on this page run with the workspace's test suite, which needs Rust and Git
installed. CI runs the same command on macOS and Windows:

```sh
cargo test --workspace --locked
```

To run only the hostile-repository and isolation tests of the Git engine:

```sh
cargo test -p gitmedussa-core --locked hostile
cargo test -p gitmedussa-core --locked --test work_tree_traps --test diff_traps --test git_env_isolation --test only_the_engine_starts_processes
```

The first filter matches the tests in `git/run/hostile.rs` by module name. The author of this page
did not run these commands. To see which dependencies a release build includes:

```sh
cargo tree --locked -p gitmedussa --target aarch64-apple-darwin -e normal
```

[run]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs
[command]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs
[commandtests]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command/tests.rs
[pinning]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/pinning.rs
[hostile]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/hostile.rs
[opentests]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/open_tests.rs
[scan]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/only_the_engine_starts_processes.rs
[wttraps]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/work_tree_traps.rs
[difftraps]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/diff_traps.rs
[envtest]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/git_env_isolation.rs
[worktree]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/work_tree.rs
[repo]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/repo.rs
[locate]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/locate.rs
[stream]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/stream.rs
[silence]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs
[tree]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/tree.rs
[objreader]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs
[disk]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/work_tree/disk.rs
[limit]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/limit.rs
[record]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/record.rs
[commitobj]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/commit_object.rs
[watch]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/mod.rs
[store]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/store.rs
[text]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/text.rs
[display]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/display.rs
[format]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/commit_details/format.rs
[filemenu]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/file_menu.rs
[benchdiff]: https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/bench/diff.rs
