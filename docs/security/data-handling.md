# What gitMedussa does with your data

This page says what gitMedussa reads, what it writes and where, and what leaves your computer. The
summary and the sections up to "What leaves your computer" are for everyone; the section
[For engineers](#for-engineers-the-detail-with-sources) gives the detail, with a link to the code
for each statement; [Known gaps](#known-gaps) lists what was not verified.

!!! abstract "In short"
    **gitMedussa 0.5.1 only reads your repositories.** It is a viewer: it cannot commit, fetch or
    change a repository, and it tells Git not to use the network.

    **It keeps one file on your disk**, a plain-text settings file in its own folder: the folders
    of your open and recent repositories, some remote and branch-folder names, and your view
    choices. No file contents, no commit data, no credentials.

    **Its own code sends nothing over the network.** It has no telemetry, no account, no update
    check and no crash reporting. The one exception is the link in its About card, which opens the
    project's page in your browser when you click it. This comes from reading its code and its
    list of libraries; nobody watched the installed program's network traffic.

    **Can opening a repository you do not trust run a program on your computer?** gitMedussa is
    designed so that it cannot, and tests check several of the routes Git offers for it. There are
    named gaps: a bare repository (a Git folder with no working files) inside a clone, a filter (a
    program Git runs when it reads a file) added at the very moment gitMedussa reads, hooks
    (programs a repository asks Git to run when something happens) and many Git settings that no
    test has set up as a trap, submodules during the file history and blame, which no test
    covers, and an old Git. The detail is
    in the [threat model](threat-model.md#known-gaps).

    **Not known:** what macOS, Windows and the interface library keep on their own, and what the
    accessibility support exposes of the window's text.

    **Who checked this.** An AI agent wrote this page from the code of version 0.5.1. A second AI
    agent checked an earlier version against the code and settings on 2026-12-13; the page was
    rewritten after that check. A third AI agent, which wrote none of it, re-checked the
    revised pages on 2026-12-13, and its corrections were applied; what it did not check, among them Windows, Git's source and release notes, Git 2.31.0, the shipped programs and the `unsafe` code, is listed in the [threat model's appendix](threat-model-evidence.md#how-this-model-was-made).
    The author ran no test for this page; the third agent ran the core tests once, on one Mac
    ([details](threat-model-evidence.md#how-this-model-was-made)). No human security audit has
    taken place. The installers are not signed; see
    [Releases and supply chain](releases-and-supply-chain.md).

!!! tip "What you can do"
    - **To remove what gitMedussa keeps,** quit it and delete its settings folder (below). The next
      start uses the defaults: your open tabs, recent list and view choices are gone. Your
      repositories are not touched.
    - **Do not paste a copied file path into a terminal without looking at it.** "Copy file path"
      copies a file's name as it is, including line feeds and control characters.
    - **Keep Git current, and, if you do not use bare repositories, consider
      `safe.bareRepository=explicit`** in your own Git configuration. Why, and what each needs, is in the
      [threat model](threat-model.md#known-gaps).
    - **Check each download** against `SHA256SUMS`
      ([how, and what it proves](releases-and-supply-chain.md#checking-a-download-with-sha256sums)).

The words that say what backs a statement (Tested, Read in the code, Searched, Not verified) are
the same on the three security pages; they are explained in the
[threat model](threat-model.md#how-to-read-the-status).

## What it reads

**Your repositories, through Git.** gitMedussa does not read Git's files itself for the history,
the branches or the diffs. It starts the `git` program found on your computer and reads what Git
prints. The full list of Git commands it can run is a closed list in the code (see
[The Git commands it runs](#the-git-commands-it-runs) below).

**Working files, directly.** To show the diff of an uncommitted change and the blame of a file on
disk, gitMedussa opens the file itself. It opens only ordinary files inside the repository's
working folder, never follows a symbolic link, and reads at most a fixed amount.

**A few of Git's own state files.** To show that a merge or rebase is in progress, and to list
stashes (saved sets of unfinished changes), it reads small files in the repository's Git folder.
It runs nothing to do so.

**Its settings file**, at start.

**Changes on disk, through the file watcher.** While a repository is open, gitMedussa asks the
operating system to report changes in its working folder and its Git folder (FSEvents on macOS,
`ReadDirectoryChangesW` on Windows), so the view can refresh by itself. It receives file paths, not
contents. A repository on a network volume is not watched.

**The clipboard, only when you paste.** gitMedussa reads the clipboard only when you paste into
one of its text boxes. It writes to the clipboard only when you ask: copying a commit hash, a
file's object id or MD5 in the diff view, the suggested `git commit-graph write --reachable`
command, a file path ("Copy file path"), or text you copy or cut in a text box.

**Some environment variables**: `PATH` (to find Git) and, on Windows when `PATH` has no Git,
`ProgramW6432`, `ProgramFiles`, `ProgramFiles(x86)` and `LOCALAPPDATA`; `HOME` on macOS or
`APPDATA` on Windows (to find the settings folder); `HOME` or `USERPROFILE` (to show paths in your
home folder as `~`); and three of its own, `GITMEDUSSA_SETTINGS_DIR`, `GITMEDUSSA_DEBUG` and
`GITMEDUSSA_DIFF_DEMO`, which are for tests and development. Before each Git command it goes
through the whole environment to remove every `GIT_*` variable and five others; the rest is passed
to Git (see [the threat model](threat-model.md), T64 to T66).

## What it writes, and where

In normal use gitMedussa writes one settings file, `settings.txt`, with a temporary file and up to
five backups beside it, in a folder of its own:

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/gitMedussa` |
| Windows | `%APPDATA%\gitMedussa` |

If the environment variable `GITMEDUSSA_SETTINGS_DIR` is set, that folder is used instead. If no
folder can be found, the settings stay in memory for the session.

**To remove it,** quit gitMedussa and delete that folder. The next start finds no file and uses
the defaults; the file is made again at the first save.

The file is plain text. What it holds, by key:

| Key or section | What it holds |
| --- | --- |
| `tab` | The folder of each open repository tab (up to 100) |
| `active` | Which tab is active |
| `recent` | The folders of up to 10 recently opened repositories |
| `diff.mode`, `diff.word`, `diff.ignore_whitespace`, `diff.whole_file` | Your diff view choices |
| `details.layout`, `uncommitted.layout`, `stash.layout` | Path or Tree view of the file lists |
| `columns.*`, `panel.left`, `panel.right`, `layout.*` | Column and panel sizes, and whether the left panel is collapsed |
| `panel.details_collapsed` | Read and written, but not used by gitMedussa |
| `[folds <folder>]` | Per repository: which sections, remote groups and branch folders of the left panel you opened or closed. These lines name remote names and branch folder names, for example `feature/ui` |

So the file contains the folder paths of your repositories, and for open and recent repositories
some remote names and branch folder names. It holds no file contents, no commit data, no
credentials.

When the file cannot be read, gitMedussa does not overwrite it: it moves it aside in the same
folder as `settings.txt.unreadable-<time>`, keeps the newest five such copies, and starts with the
defaults. The details are in [The settings file](../development/settings-file.md).

**Temporary files.** Each save writes a temporary file next to `settings.txt` and renames it over
the old one, so a crash of the program leaves the old file or the new one, not half a file. The
folder itself is not flushed to disk after the rename, so this is not shown for a power cut.

**Logs.** gitMedussa writes no log file and installs no logger, so messages that libraries log
internally are dropped. It prints to standard output or standard error only in these cases:
`--version`; a command line it does not understand; the developer variables `GITMEDUSSA_DEBUG` and
`GITMEDUSSA_DIFF_DEMO`; the benchmark mode when it cannot write its result file; and, if the
program ever stops on an internal error (a panic), Rust's panic message just before it ends.
Started from the Finder or the Start menu, there is no terminal to show these lines; where the
operating system sends them was not examined.

**The benchmark mode.** The program has a measuring mode, started from a command line with
`--bench`. It is part of the program you download. In that mode it writes the result file you name
with `--out`, and one scenario writes empty marker files in a folder the benchmark script names.
It does not read or write the settings file. You only meet this mode if you start it yourself.

## What it never writes: your repositories

gitMedussa 0.5.1 is built never to change a repository. Every Git command it can run is one that
reads. On top of that:

- It sets `GIT_OPTIONAL_LOCKS=0` for every Git command. This is the environment form of Git's
  `--no-optional-locks`: Git then skips the update of its index (Git's list of what is staged)
  that commands such as `git status` would otherwise write back while reading.
- It never creates Git's commit-graph file (an optional Git file that speeds up reading a long
  history), even when a large history would load faster with one. It shows a hint with the
  command instead.
- It never writes a working file. Its own reads of working files open them for reading only.

A test backs this. It sets up a repository that tempts Git to write (stale file times, the
untracked-files cache switched on), runs every Git command gitMedussa can make, and compares every
file in the folder, the Git folder included, before and after. Nothing may change. A second test
does the same for the reads of working files with hook programs in place; a hook is a program a
repository asks Git to run when something happens, such as a checkout. See
[the threat model](threat-model.md) for the exact tests and what they do not cover.

## What leaves your computer

**Nothing, from gitMedussa's own code, as far as the author's search found.** How this was
checked:

- A search of the product code (`crates/*/src`) for network code: sockets, `std::net`, web clients
  (`reqwest`, `ureq`, `hyper`, `http_client`) and `open_url`. The only match is the About card's
  link.
- The libraries built into each installer (from `cargo tree`, for the three release targets) were
  searched by name for web clients, encryption libraries, network sockets and screen capture. None
  was found. The names are listed [below](#network).
- GPUI, the user-interface library (from the Zed editor project) that draws the windows, carries
  an interface for web requests. gitMedussa starts GPUI in a way that leaves GPUI's placeholder in
  place, which refuses every request.

**Git is told not to use the network.** Every Git command gets `-c protocol.allow=never`,
`GIT_ALLOW_PROTOCOL=none` and `GIT_NO_LAZY_FETCH=1`. Together they stop any transport: no fetch,
no remote helper, no SSH command, and no "lazy fetch" of missing objects in a partial clone (a
clone that leaves out some data and fetches it later when needed). Tests check the partial-clone
case.

**The About card's link.** Clicking the address in the About card asks your system to open
`https://github.com/davidbejar/gitmedussa` in your default browser. That is the only address in
gitMedussa's code, and nothing is sent unless you click it.

**The About card's notices link.** From version 0.7.0 the card also asks your system to open one
file with your program for text files: `THIRD-PARTY-NOTICES.txt` of the installation, found from
the program's own place. No name from a repository or from your settings goes into that path, and
nothing is sent over the network by gitMedussa.

**No telemetry, no account, no update check, no crash reporting** in gitMedussa's code (same search
as above, and no such library; this is the code, not watched traffic). gitMedussa does not know
whether a newer version exists; you find new versions on the
[Releases page](https://github.com/davidbejar/gitmedussa/releases).

**Credentials.** gitMedussa never asks for, reads or stores a password, token or key. It runs no
command that would need one, and it tells Git never to prompt (`GIT_TERMINAL_PROMPT=0`).

**What your system may do on its own.** The first time you open a downloaded program, macOS
(Gatekeeper) and Windows (SmartScreen), the checks each system runs on downloaded programs, may
make their own checks. If gitMedussa crashes, your system may keep a crash report and, depending on
your system settings, send it to Apple or Microsoft. These belong to the operating system;
gitMedussa's code does not start them, and they were not examined for this page.

## For engineers: the detail, with sources

Links go to the files on `main`. The last column uses the words of the
[legend](threat-model.md#how-to-read-the-status): Tested, Read in the code, Searched, Not verified.

### Where the settings live and how they are written

| Statement | Source | Status |
| --- | --- | --- |
| Folder: `HOME/Library/Application Support/gitMedussa` on macOS, `APPDATA\gitMedussa` on Windows, or `GITMEDUSSA_SETTINGS_DIR` if set; only an absolute `HOME` or `APPDATA` is used. `XDG_CONFIG_HOME` is read only on systems that are not products | [`settings/folder.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/folder.rs) (`resolve_folder`) | Tested (unit tests in the same file) |
| A missing file gives the defaults and is not written until the first save | [`settings/store.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/store.rs), test `a_missing_file_gives_the_defaults_without_a_notice_and_without_writing` | Tested |
| Writes go to a new temporary file (`create_new`), are flushed with `sync_all`, then renamed over `settings.txt`; the folder is not flushed | [`settings/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/file.rs) (`write_atomic`) | Tested |
| On macOS the file is created with mode `0600` and the folders it creates with `0700`; a folder that already exists keeps its mode | same file (`RealFs`), test `the_file_and_the_folders_made_are_for_the_user_alone` (Unix only) | Tested, on Unix |
| On Windows no access rights are set; the file gets what `%APPDATA%` gives | same file | Read in the code |
| A file over 1 MiB, not text, or without the header line is moved aside, never overwritten; a link in place of the file is moved as a link, its target untouched; at most five backups | [`settings/store.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/store.rs), [`settings/backup.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/backup.rs); tests such as `a_link_in_place_of_the_file_is_moved_and_its_target_is_not_touched`, `only_the_newest_five_backups_are_kept` | Tested |
| The parser did not panic on the fixed-seed random inputs of its test | [`settings/text.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/text.rs), test `fixed_seed_fuzz_never_panics_and_what_is_read_writes_back` | Tested, with fixed-seed random input; no fuzzing tool is used |
| The settings code prints and logs nothing | search of `settings/` for print and log calls: the only matches are inside test modules | Searched |

### Every place the product writes to disk

A search of the product code (`crates/gitmedussa/src`, `crates/gitmedussa-core/src`) for
`fs::write`, `File::create`, `rename`, `remove_file`, `create_dir`, `OpenOptions` and `DirBuilder`,
leaving out test modules, finds writes in two places only:

- the settings code (`settings/file.rs`, `settings/backup.rs`): the file, its temporary file, its
  backups and their pruning;
- the benchmark mode (`crates/gitmedussa/src/bench/`): the `--out` result file
  ([`bench/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/bench/mod.rs))
  and the empty marker files of the change scenario
  ([`bench/change.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/bench/change.rs)).

The other matches open files or folders for reading
([`work_tree/disk.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/work_tree/disk.rs),
[`watch/windows.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/windows.rs)).
Status: Searched. Writes made by the libraries gitMedussa uses (GPUI, the system frameworks) are not
covered by this search.

### What it prints

A search of the two product crates for `println!`, `eprintln!`, `dbg!`, `log::`, `tracing::` and
logger set-up, leaving out test modules, finds: the `--version` line and the error and usage for a
bad command line
([`lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs)); the
`GITMEDUSSA_DEBUG` line "first frame presented" and the message for an unknown
`GITMEDUSSA_DIFF_DEMO` name (same file); and "cannot write" in the benchmark mode
([`bench/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/bench/mod.rs),
`bench/repo.rs`). No logger is installed and no panic hook is set. The release build ends on a
panic (`panic = "abort"` in
[`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml)), after Rust's
default message. On Windows the release program has no console
([`main.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main.rs)).
Status: Searched.

### The Git commands it runs

Every Git command is one of the typed runs in
[`git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs)
(the `Run` and `OutsideRun` enums). In Git's terms they are: `--version`, `rev-parse`, `log`
(history, stashes, file history), `for-each-ref`, `remote`, `cat-file --batch` and
`--batch-check`, `check-attr`, `config` (two fixed read forms), `diff-tree`, `status`, `ls-files`,
`merge-base --is-ancestor` and `blame`. None of them writes to a repository when run as built
here.

| Statement | Source | Status |
| --- | --- | --- |
| No caller can build a Git command line; only these templates exist | `git/run.rs` (module comment); test `every_typed_run_has_exactly_the_pinned_command_line_and_environment` in [`git/run/pinning.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/pinning.rs) | Tested |
| Only the engine's command file starts a `git` process; the benchmark mode is the one listed exception, and starts `/usr/bin/footprint` and `ps` to read its own memory ([`bench/diff.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/bench/diff.rs), `output_of`) | test `only_the_engine_command_file_starts_a_process` in [`tests/only_the_engine_starts_processes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/only_the_engine_starts_processes.rs). It scans the text of the two product crates, so it does not cover processes that libraries or the system start, such as the browser for the About link or the text editor for the notices link | Tested |
| `GIT_OPTIONAL_LOCKS=0` on every command | `ENV` in [`git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs) | Tested (pinning test) |
| No command changes any file in the repository folder, Git folder included, on an armed repository with stale file times and `core.untrackedCache=true` | test `no_typed_run_starts_a_program_or_writes_whatever_the_data` in [`git/run/hostile.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/hostile.rs) | Tested |
| The working-file reads leave every file under `.git` (and a submodule's Git folder) unchanged | test `no_read_starts_a_program_or_changes_anything_under_git` in [`tests/work_tree_traps.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/work_tree_traps.rs) | Tested |
| Opening does not write a commit-graph file | test `opening_does_not_write_a_commit_graph` in [`git/run/open_tests.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/open_tests.rs) | Tested |

### Network

| Statement | Source | Status |
| --- | --- | --- |
| `-c protocol.allow=never`, `GIT_ALLOW_PROTOCOL=none`, `GIT_NO_LAZY_FETCH=1`, `GIT_TERMINAL_PROMPT=0` on every command | `GLOBAL_ARGS` and `ENV` in `git/run/command.rs` | Tested (pinning test) |
| A partial clone does not fetch missing objects, even when its own configuration allows its protocol. `GIT_NO_LAZY_FETCH` needs Git 2.45, as the code's comment says; on older Git the protocol settings alone stop the fetch, which was tried on Git 2.54 only | tests `a_partial_clone_does_not_fetch_missing_objects`, `a_partial_clone_that_allows_its_own_protocol_still_does_not_fetch` in `git/run/open_tests.rs`, which read with `cat-file -p` through the engine, on the Git the tests ran with | Tested |
| No network code in the product | search of `crates/*/src` for `TcpStream`, `UdpSocket`, `std::net`, `http_client`, `reqwest`, `ureq`, `hyper`, `open_url`: one match, [`about.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/about.rs) | Searched |
| No web, encryption or socket library in the release builds | `cargo tree` for the three release targets; the names searched are listed below the table | Searched |
| GPUI's web client is a placeholder that refuses every request | gitMedussa starts GPUI with `gpui_platform::application()` ([`lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs)), which installs GPUI's `NullHttpClient`; gitMedussa never calls `with_http_client` or `set_http_client`. Read in GPUI's source at the pinned commit (`crates/gpui/src/app.rs`, `crates/gpui_platform`) | Read in the code |
| The About link opens exactly `https://github.com/davidbejar/gitmedussa`, only on a click | `about.rs` (`REPOSITORY_URL`, `open_repository_page`); [`tests/about.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/tests/about.rs) checks the address GPUI's test platform records | Tested |
| The notices link opens only `THIRD-PARTY-NOTICES.txt` of the installation, only on a click | [`third_party.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/third_party.rs); [`tests/about.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/tests/about.rs) checks the path GPUI's test platform records | Tested |
| gitMedussa reads and writes no credentials and no keychain entry | search for GPUI's `read_credentials` and `write_credentials` in the product code: none | Searched |

**The library search.** The command was `cargo tree --offline --locked -p gitmedussa --target <t>
-e normal` for `aarch64-apple-darwin`, `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`, run
again in round 0.6.2 with cargo 1.100.1, as the builds use. It is the resolved list of libraries (crates, in Rust's
word), not an inspection of the shipped program. None of these common network and screen-capture
libraries was found: `reqwest`, `hyper`, `h2`, `quinn`, `rustls`, `native-tls`, `openssl`, `curl`,
`ureq`, `isahc`, `surf`, `attohttpc`, `tokio`, `mio`, `polling`, `async-io`, `async-net`, `smol`,
`socket2`, `tungstenite`, `async-tungstenite`, `dioxus`, `zbus`, `scap`, `zed-scap`,
`objc2-screen-capture-kit`. The web-related libraries present are `gpui_http_client` (GPUI's interface
crate), `http`, `http-body` and `url`; they describe web requests and none of them opens a
connection. `tokio`, `polling`, `async-io` and `zbus` are in
[`Cargo.lock`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.lock) for other targets.

## Known gaps

- **What the operating system and GPUI store on their own.** For example, macOS may keep
  preferences for gitMedussa's bundle identifier (its name for the system), saved window
  state, or the last folder used in the Open dialog; Windows may keep recent-item lists. Not
  examined.
- **Crash reports and first-launch checks** made by macOS or Windows. Not examined.
- **Where printed lines go.** What a panic message contains, and where standard error goes when
  gitMedussa is started from the Finder or the Start menu. Not examined.
- **Accessibility.** GPUI's accessibility support (AccessKit, the library that lets screen readers
  and other local programs read the window's text) is built in and not switched off. It talks to
  the system's accessibility interface on your own computer. What it exposes of the window's text
  was not examined.
- **The shipped programs themselves.** The network statements come from the source and the
  resolved list of libraries, not from watching the installed program's traffic.
- **Git's own behaviour beyond the tests.** The tests run on the Git of the machine that runs them
  (the maintainer's Mac, Git 2.54, and GitHub's machines). gitMedussa accepts Git 2.31.0 and
  newer; no test has run on 2.31.0.
- **Windows file permissions** of the settings folder: not set by the code, not tested.
- **Git's own configuration on your computer still applies.** For example, if your global Git
  configuration asks Git to write trace logs (`trace2.*`, Git's own diagnostic log), Git will
  write them while gitMedussa reads. That is your configuration, not the repository's: Git's
  documentation says it ignores these settings in a repository's own configuration.
