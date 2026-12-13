# What gitMedussa does with your data

This page says what gitMedussa reads, what it writes and where, and what leaves your computer. The
first part is for anyone who uses the application; the second part gives engineers the detail, with
a link to the code for each statement; the last part lists what was not verified.

It describes version 0.5.1, read from the code on `main`. Every statement is marked by what backs
it: the code that does it, a test that checks it, or "not verified". A test named here exists in
the repository and was found by its name and the code it covers; the main hostile-repository tests
were read in full. None was run for this page.

## In short

- **It reads the repositories you open**, through the Git installed on your computer, and the
  working files of those repositories.
- **It writes one settings file** in your own application folder: the folders of the repositories
  you have open or opened recently, and your view choices. Nothing else, and never inside a
  repository.
- **It never changes a repository.** Version 0.5.1 can only show a repository. It runs no Git
  command that commits, moves a branch, fetches or rewrites anything, and it tells Git not to
  refresh the index while reading.
- **Its own code sends nothing over the network.** It tells Git not to use the network. The one
  outbound action is the link in the About card, which opens the project's page in your browser
  when you click it.
- **No telemetry, no account, no update check, no crash reporting** in its code.

## What it reads

**Your repositories, through Git.** gitMedussa does not read Git's files itself for the history,
the branches or the diffs. It starts the `git` program found on your computer and reads what Git
prints. The full list of Git commands it can run is a closed list in the code (see
[The Git commands it runs](#the-git-commands-it-runs) below).

**Working files, directly.** To show the diff of an uncommitted change and the blame of a file on
disk, gitMedussa opens the file itself. It opens only ordinary files inside the repository's
working folder, never follows a symbolic link, and reads at most a fixed amount.

**A few of Git's own state files.** To show that a merge or rebase is in progress, and to list
stashes, it reads small files in the repository's Git folder. It runs nothing to do so.

**Its settings file**, at start.

**Changes on disk, through the file watcher.** While a repository is open, gitMedussa asks the
operating system to report changes in its working folder and its Git folder (FSEvents on macOS,
`ReadDirectoryChangesW` on Windows), so the view can refresh by itself. It receives file paths, not
contents. A repository on a network volume is not watched.

**The clipboard, only when you paste.** gitMedussa reads the clipboard only when you paste into
one of its text boxes. It writes to the clipboard only when you ask: copying a commit hash, the
suggested `git commit-graph write --reachable` command, a file path ("Copy file path"), or text you
copy or cut in a text box.

**Some environment variables**: `PATH` (to find Git), `HOME` on macOS or `APPDATA` on Windows (to
find the settings folder), and three of its own, `GITMEDUSSA_SETTINGS_DIR`, `GITMEDUSSA_DEBUG` and
`GITMEDUSSA_DIFF_DEMO`, which are for tests and development.

## What it writes, and where

gitMedussa writes one file, `settings.txt`, in a folder of its own:

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/gitMedussa` |
| Windows | `%APPDATA%\gitMedussa` |

If the environment variable `GITMEDUSSA_SETTINGS_DIR` is set, that folder is used instead. If no
folder can be found, the settings stay in memory for the session.

The file is plain text. What it holds, by key:

| Key or section | What it holds |
| --- | --- |
| `tab` | The folder of each open repository tab (up to 100) |
| `active` | Which tab is active |
| `recent` | The folders of up to 10 recently opened repositories |
| `diff.mode`, `diff.word`, `diff.ignore_whitespace`, `diff.whole_file` | Your diff view choices |
| `details.layout`, `uncommitted.layout`, `stash.layout` | Path or Tree view of the file lists |
| `columns.*`, `panel.left`, `panel.right`, `layout.*` | Column and panel sizes, and whether the left panel is collapsed |
| `panel.details_collapsed` | Read and written, but not used by the application |
| `[folds <folder>]` | Per repository: which sections, remote groups and branch folders of the left panel you opened or closed. These lines name remote names and branch folder names, for example `feature/ui` |

So the file names your repositories' folders, and for open and recent repositories some remote
names and branch folder names. It holds no file contents, no commit data, no credentials.

When the file cannot be read, gitMedussa does not overwrite it: it moves it aside in the same
folder as `settings.txt.unreadable-<time>`, keeps the newest five such copies, and starts with the
defaults. The details are in [The settings file](../development/settings-file.md).

**Temporary files.** Each save writes a temporary file next to `settings.txt` and renames it over
the old one, so a crash never leaves half a file.

**Logs.** gitMedussa writes no log file. It prints a line to the terminal only in a few developer
cases (an unknown command-line option, `GITMEDUSSA_DEBUG`).

**The benchmark mode.** The program has a measuring mode, started from a command line with
`--bench`. It is part of the program you download. In that mode it writes the result file you name
with `--out`, and one scenario writes empty marker files in a folder the benchmark script names.
It does not read or write the settings file. You only meet this mode if you start it yourself.

## What it never writes: your repositories

Version 0.5.1 is read-only. Every Git command it can run is one that reads. On top of that:

- It sets `GIT_OPTIONAL_LOCKS=0` for every Git run. This is the environment form of Git's
  `--no-optional-locks`: Git then skips the index refresh that commands such as `git status`
  would otherwise write back while reading.
- It never creates Git's commit-graph file, even when a large history would load faster with one.
  It shows a hint with the command instead.
- It never writes a working file. Its own reads of working files open them for reading only.

What backs this: a test runs every Git command the application can make against a repository set
up to tempt Git into writing (file times that no longer match the index, the untracked-files cache
switched on) and compares every file in the folder, Git folder included, before and after. Nothing
may change. A second test does the same for the reads of working files with hook programs in
place. See
[the threat model](threat-model.md) for the exact tests and what they do not cover.

## What leaves your computer

**Nothing, from gitMedussa's own code, as far as this review found.** How this was checked:

- A search of the product code (`crates/*/src`) for network code: sockets, `std::net`, HTTP
  clients (`reqwest`, `ureq`, `hyper`, `http_client`) and `open_url`. The only match is the About
  card's link.
- A look at the dependencies that are built into each installer (`cargo tree` for the three
  release targets), searched by name for HTTP clients, TLS libraries, socket and async network
  crates and screen-capture crates (the names are listed in the detail below): none is among
  them.
- GPUI, the interface library, carries an HTTP client interface. gitMedussa starts GPUI in a way
  that leaves GPUI's placeholder client in place, which refuses every request.

**Git is told not to use the network.** Every Git run gets `-c protocol.allow=never`,
`GIT_ALLOW_PROTOCOL=none` and `GIT_NO_LAZY_FETCH=1`. Together they stop any transport: no fetch,
no remote helper, no SSH command, and no "lazy fetch" of missing objects in a partial clone. Tests
check the partial-clone case.

**The About card's link.** Clicking the address in the About card asks your system to open
`https://github.com/davidbejar/gitmedussa` in your default browser. That is the only address in the
application's code, and nothing is sent unless you click it.

**No telemetry, no account, no update check, no crash reporting.** None of these exists in the
product code (same search as above, and no such dependency). gitMedussa does not know whether a
newer version exists; you find new versions on the
[Releases page](https://github.com/davidbejar/gitmedussa/releases).

**Credentials.** gitMedussa never asks for, reads or stores a password, token or key. It runs no
command that would need one, and it tells Git never to prompt (`GIT_TERMINAL_PROMPT=0`).

**What your system may do on its own.** The first time you open a downloaded program, macOS
(Gatekeeper) and Windows (SmartScreen) may make their own checks. If the application crashes, your
system may keep a crash report and, depending on your system settings, send it to Apple or
Microsoft. These belong to the operating system; gitMedussa's code does not start them, and they
were not examined for this page.

## For engineers: the detail, with sources

Links go to the files on `main`. "Tested" means a test in the repository asserts it.

### Where the settings live and how they are written

| Statement | Source | Status |
| --- | --- | --- |
| Folder: `HOME/Library/Application Support/gitMedussa` on macOS, `APPDATA\gitMedussa` on Windows, or `GITMEDUSSA_SETTINGS_DIR` if set; only an absolute `HOME` or `APPDATA` is used | [`settings/folder.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/folder.rs) (`resolve_folder`) | Verified and tested (unit tests in the same file) |
| Writes go to a new temporary file (`create_new`), are flushed with `sync_all`, then renamed over `settings.txt` | [`settings/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/file.rs) (`write_atomic`) | Verified and tested |
| On macOS the file is created with mode `0600` and the folders it creates with `0700` | same file (`RealFs`), test `the_file_and_the_folders_made_are_for_the_user_alone` (Unix only) | Verified and tested on Unix. A folder that already exists keeps its mode |
| On Windows no access rights are set; the file gets what `%APPDATA%` gives | same file | Verified (by absence), not tested |
| A file over 1 MiB, not text, or without the header line is moved aside, never overwritten; a link in place of the file is moved as a link, its target untouched; at most five backups | [`settings/store.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/store.rs), [`settings/backup.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/backup.rs); tests such as `a_link_in_place_of_the_file_is_moved_and_its_target_is_not_touched`, `only_the_newest_five_backups_are_kept` | Verified and tested |
| The parser never panics on any input | [`settings/text.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/text.rs), test `fixed_seed_fuzz_never_panics_and_what_is_read_writes_back` | Tested with fixed-seed random input; no fuzzing tool is used |
| The store logs nothing of the file's content | [The settings file](../development/settings-file.md) | From the document; not checked line by line |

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
Status: verified by search, not by a test. Writes made by the libraries the application uses (GPUI,
the system frameworks) are not covered by this search.

### The Git commands it runs

Every Git run is one of the typed runs in
[`git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs)
(the `Run` and `OutsideRun` enums). In Git's terms they are: `--version`, `rev-parse`, `log`
(history, stashes, file history), `for-each-ref`, `remote`, `cat-file --batch` and
`--batch-check`, `check-attr`, `config` (two fixed read forms), `diff-tree`, `status`, `ls-files`,
`merge-base --is-ancestor` and `blame`. None of them writes to a repository when run as built
here.

| Statement | Source | Status |
| --- | --- | --- |
| No caller can build a Git command line; only these templates exist | `git/run.rs` (module comment); test `every_typed_run_has_exactly_the_pinned_command_line_and_environment` in [`git/run/pinning.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/pinning.rs) | Verified and tested |
| Only the engine's command file starts a `git` process | test `only_the_engine_command_file_starts_a_process` in [`tests/only_the_engine_starts_processes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/only_the_engine_starts_processes.rs) | Verified and tested, with one listed exception: the benchmark mode starts `/usr/bin/footprint` and `ps` to read its own memory ([`bench/diff.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/bench/diff.rs), `output_of`) |
| `GIT_OPTIONAL_LOCKS=0` on every run | `ENV` in [`git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs) | Verified and tested (pinning test) |
| No run changes any file in the repository folder, Git folder included, on an armed repository with stale file times and `core.untrackedCache=true` | test `no_typed_run_starts_a_program_or_writes_whatever_the_data` in [`git/run/hostile.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/hostile.rs) | Verified and tested |
| The working-file reads leave every file under `.git` (and a submodule's Git folder) unchanged | test `no_read_starts_a_program_or_changes_anything_under_git` in [`tests/work_tree_traps.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/work_tree_traps.rs) | Verified and tested |
| Opening does not write a commit-graph file | test `opening_does_not_write_a_commit_graph` in [`git/run/open_tests.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/open_tests.rs) | Verified and tested |

### Network

| Statement | Source | Status |
| --- | --- | --- |
| `-c protocol.allow=never`, `GIT_ALLOW_PROTOCOL=none`, `GIT_NO_LAZY_FETCH=1`, `GIT_TERMINAL_PROMPT=0` on every run | `GLOBAL_ARGS` and `ENV` in `git/run/command.rs` | Verified and tested (pinning test) |
| A partial clone does not fetch missing objects, even when its own config allows its protocol | tests `a_partial_clone_does_not_fetch_missing_objects`, `a_partial_clone_that_allows_its_own_protocol_still_does_not_fetch` in `git/run/open_tests.rs` | Verified and tested on the Git the tests ran with. `GIT_NO_LAZY_FETCH` needs Git 2.45; on older Git the protocol settings stop the fetch, which was tried on Git 2.54 only |
| No network code in the product | search of `crates/*/src` for `TcpStream`, `UdpSocket`, `std::net`, `http_client`, `reqwest`, `ureq`, `hyper`, `open_url`: one match, [`about.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/about.rs) | Verified by search |
| No HTTP, TLS or socket crate in the release builds | `cargo tree --offline --locked -p gitmedussa --target <t> -e normal` for `aarch64-apple-darwin`, `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`, searched for `reqwest`, `hyper`, `h2`, `quinn`, `rustls`, `native-tls`, `openssl`, `curl`, `ureq`, `isahc`, `surf`, `attohttpc`, `tokio`, `mio`, `polling`, `async-io`, `async-net`, `smol`, `socket2`, `tungstenite`, `async-tungstenite`, `dioxus`, `zbus`, `scap`, `zed-scap`, `objc2-screen-capture-kit`: none found. The HTTP-related crates present are `http_client` (Zed's interface crate), `http`, `http-body` and `url`, none of which opens a connection. `tokio`, `socket2`, `smol`, `async-net` and `zed-scap` are in [`Cargo.lock`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.lock) for other targets | Verified by `cargo tree` (cargo 1.99.1 locally; the builds use 1.100.1). This is the resolved dependency graph, not an inspection of the shipped binary |
| GPUI's HTTP client is a placeholder that refuses every request | gitMedussa starts GPUI with `gpui_platform::application()` ([`lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs)), which installs GPUI's `NullHttpClient`; gitMedussa never calls `with_http_client` or `set_http_client`. Read in GPUI's source at the pinned commit (`crates/gpui/src/app.rs`, `crates/gpui_platform`) | Verified by reading, not tested |
| The About link opens exactly `https://github.com/davidbejar/gitmedussa`, only on a click | `about.rs` (`REPOSITORY_URL`, `open_repository_page`); [`tests/about.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/tests/about.rs) checks the address GPUI's test platform records | Verified and tested |
| The application reads and writes no credentials and no keychain entry | search for GPUI's `read_credentials` and `write_credentials` in the product code: none | Verified by search |

## What was not verified

- **What the operating system and GPUI store on their own.** For example, macOS may keep
  preferences for the application's bundle identifier, saved window state, or the last folder used
  in the Open dialog; Windows may keep recent-item lists. Not examined.
- **Crash reports and first-launch checks** made by macOS or Windows. Not examined.
- **Accessibility.** GPUI's accessibility support (AccessKit) is built in and not switched off.
  It talks to the system's accessibility interface on your own computer. What it exposes of the
  window's text was not examined.
- **The shipped binaries themselves.** The network statements come from the source and the
  resolved dependency graph, not from watching the installed application's traffic.
- **Git's own behaviour beyond the tests.** The tests run on the Git of the machine that runs them
  (the maintainer's Mac, Git 2.54, and GitHub's runners). gitMedussa accepts Git 2.31.0 and newer;
  no test has run on 2.31.0.
- **Windows file permissions** of the settings folder: not set by the code, not tested.
- **Git's own configuration on your computer still applies.** For example, if your global Git
  configuration asks Git to write trace logs (`trace2.*`), Git will write them while gitMedussa
  reads. That is your configuration, not the repository's: Git ignores these keys in a
  repository's own configuration.
