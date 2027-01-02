# Threat model

This page asks what could go wrong if you open a repository you do not trust, or install
gitMedussa, and what the code does about each case. The full evidence for every row, with the
tests by name and links to the source, is in the appendix,
[Threat model: the evidence](threat-model-evidence.md).

!!! abstract "In short"
    **What gitMedussa is.** Version 0.5.1 is a read-only viewer: it shows repositories and changes
    none. It runs Git commands that only read, from a fixed list in its code.

    **Can opening a repository you do not trust run a program on your computer?** gitMedussa is
    designed so that it cannot. Tests show it holding, on gitMedussa's own commands, against
    filters (programs Git runs when it reads a file, Git LFS for example), file-system monitors,
    the main signature program, text conversion in blame, and hooks (programs a repository asks
    Git to run when something happens) during the reads of working files. For external diff
    programs, text conversion in the history, and submodules, the tests show only that nothing
    started. There are known gaps: a bare repository (a Git folder with no working files) inside
    a clone, a filter added at the moment gitMedussa reads, hooks and many Git settings that no
    test has set up as a trap, submodules during the file history and blame, which no test
    covers, and an old Git. They are listed first, under [Known gaps](#known-gaps).

    **What is not protected.** Misleading names and invisible characters in commit messages and
    branch names are shown as they are. A repository can choose the names shown in blame and the
    history shown in the graph. A repository with millions of references is read whole into
    memory. The installers are not signed, so nothing proves who built the file you downloaded.

    **What is not known.** How the interface library orders right-to-left text, what its
    accessibility support exposes, how Git for Windows looks for helper programs, the `unsafe`
    code, and behaviour beyond about 100,000 commits.

    **The count.** 82 threats: 40 defended, 10 not reachable because gitMedussa never runs the Git
    command, or the form of it, involved, 26 not defended, 6 unknown. Of the 40 defended, 26 are
    tested, 5 are tested only in that nothing started, and 9 rest on reading the code or a
    search.

    **Who checked this.** An AI agent wrote this page. A second AI agent checked an earlier version
    against the code; what it did not check again is listed in the
    [appendix](threat-model-evidence.md#how-this-model-was-made). A third AI agent, which wrote
    none of it, re-checked the revised pages on 2026-12-13, and its corrections were applied; what it did not check, among them Windows, Git's source and release notes, Git 2.31.0, the shipped programs and the `unsafe` code, is listed in the same appendix. The author ran no test for this page; the third agent ran the core tests once,
    on one Mac. No human security audit has taken place.

!!! warning "Status: a proposal, not an accepted model"
    The maintainer has not signed this model off: it is a proposal for the maintainer to accept,
    change or reject in the security pass that the [roadmap](../project/roadmap.md) plans at the
    end of milestone 1. Until then the earlier, shorter proposal,
    [ADR-0080](../decisions/adr/0080-threat-model-for-reading-a-repository.md), stays the recorded
    one. It describes version 0.5.1 (`main` at `45fa4897`); a later version may differ. How it was
    written and checked is in the [appendix](threat-model-evidence.md#how-this-model-was-made).

!!! tip "What you can do"
    - **Keep Git current.** Some protections come from Git itself. Git has a check that refuses a
      repository owned by another user account; when it was added, and in which versions, was not
      verified here. gitMedussa's block on the lazy fetch of a partial clone uses a setting that
      needs Git 2.45, as its code says; older Git relies on the other network settings, which were
      tried on Git 2.54 only. gitMedussa accepts Git 2.31.0 and newer, and does not warn about an
      old Git.
    - **If you do not work with bare repositories, make Git refuse them.** Set it in your own
      global Git configuration: `git config --global safe.bareRepository explicit`. Git's
      documentation recommends this for people who do not use bare repositories. Git then works
      only with a bare repository named by `--git-dir` or `GIT_DIR`, so your own Git, and
      gitMedussa, which opens a folder without either, refuse every bare repository you open. Git
      honours the setting only in your system or global configuration or on the command line,
      never in a repository's. Git 2.54 refused a bare repository with this setting when the
      author tried it; gitMedussa with it was not tested, and when Git added it was not verified
      here. To undo it: `git config --global --unset safe.bareRepository`.
    - **Open repositories from sources you trust.** An unpacked archive or a shared folder that
      someone else prepared brings its own Git configuration and hooks. A plain clone does not,
      unless you open a bare repository inside it (G1).
    - **Do not paste a copied file path into a terminal without looking at it.** "Copy file path"
      copies a file's name as it is, including line feeds and control characters.
    - **To reset gitMedussa,** quit it and delete its settings folder:
      `~/Library/Application Support/gitMedussa` on macOS, `%APPDATA%\gitMedussa` on Windows. The
      next start uses the defaults ([data handling](data-handling.md)).
    - **Check a download** against `SHA256SUMS`, and know what that does not prove
      ([releases and supply chain](releases-and-supply-chain.md#checking-a-download-with-sha256sums)).

## Known gaps

Each gap is stated as a risk and its consequence. None of them is decided; each is a candidate for
the maintainer. The numbers in brackets are the rows below. Rows that are not defended by
decision, by design, or because they are outside this model's defences (your own environment,
your own Git configuration, your own `PATH` and your settings folder: T63, T66, T68, T70, T71)
are not repeated here.

**Ways a program could run**

- **G1. A bare repository inside a clone** (T27). A bare repository is a Git folder with only the
  history and no working files. A clone can carry a folder laid out as one, and if you open that
  folder, or a folder inside it, Git reads the configuration the clone supplied. gitMedussa's
  overrides on every command still apply, so the programs of the rows marked Tested still do
  not start; the settings that no test shows refused on gitMedussa's own command (T9 to T12,
  T14 to T16, T18 to T22) would then be in the clone's hands.
- **G2. A filter added at the moment of a read** (T6). A filter driver is a program Git runs when it
  reads or writes a file, Git LFS for example. Someone who can write the repository folder while
  you read it could add one after gitMedussa read the configuration and before Git runs. A
  program could then run.
- **G3. Hooks and many Git settings never set up as a trap.** A hook is a program a repository asks
  Git to run when something happens, such as a checkout. Hooks are set up as a trap only for the
  reads of working files (T17), not for the other commands (T18). Credential helpers, editors,
  aliases, the tool settings and the server-side settings (T10, T14 to T16, T19 to T22) are not
  set up as traps either. If Git started one of these programs for a read, no test would notice. A submodule's filter under a name of its own is held off
  only by one option, which no test shows at work (T23).
- **G4. An old Git** (T13, T26). The tests have never run on Git 2.31.0, the oldest Git gitMedussa
  accepts. Git has an ownership check; when it was added, and in which versions, was not
  verified here, and neither was whether Git 2.31.0 has that check or `safe.bareRepository`. On a Git without them,
  those protections are missing. `GIT_NO_LAZY_FETCH` needs Git 2.45, as gitMedussa's code says.
  gitMedussa does not warn about a Git with published vulnerabilities.
- **G5. Submodules in the file history and blame** (T25) are not tested, so whether a
  submodule's configuration can make Git start a program there is not known.
- **G6. Windows** (T40, T72). Windows junctions in the reads of working files are not tested, and Git
  commands start in a folder the repository controls; whether Git for Windows looks for helper
  programs there was not examined.
- **G7. Your own `PATH` in benchmark mode** (T73). The measuring mode you start with `--bench` runs
  `ps` by its bare name, so a `ps` earlier on your `PATH` would run.

**What you see**

- **G8. Misleading text** (T45 to T47). Invisible characters, and characters that reverse the
  display order of text, are made visible only in the diff body and the File view body. In
  commit messages, author names, branch, tag and file names, stash messages and the blame gutter
  they are shown as they are, so a name can look like something else. Zero-width characters are
  shown as they are in diffs too. How the interface library orders right-to-left text is not
  known.
- **G9. Names in blame** (T33). A committed `.mailmap` file changes the names and emails the blame
  gutter shows, so they can differ from the commit and from the graph.
- **G10. The history shown** (T34). Replace refs and grafts, which tell Git to show one commit in
  place of another, are applied, so the graph can differ from the stored commits.
- **G11. Other folders on your disk** (T28, T30, T31, T32, T41). A repository can point Git at another
  repository or folder on your disk: through a `.git` file, a linked worktree's shared folder,
  `core.worktree`, alternates (objects borrowed from another folder), or files its
  configuration names. A folder swapped for a link at the moment gitMedussa opens a working file
  could make it read a file outside the repository. gitMedussa can then show content from
  there. This is reading only;
  nothing leaves your computer.
- **G12. "Copy file path"** (T48) copies line feeds and control characters as they are. Pasted into
  a terminal, such a path could run a command.
- **G13. Your own limits on Git's search** (T65). gitMedussa removes every `GIT_*` variable before it
  runs Git, including `GIT_CEILING_DIRECTORIES` and `GIT_DISCOVERY_ACROSS_FILESYSTEM`, if you
  set them. Opening a folder may then find a repository further up than your own Git would.

**Availability**

- **G14. Output size** (T53, T54). There is no general cap on Git's output. A repository with
  millions of references, a huge configuration, or a commit that changes a very large number of
  files can use a lot of memory.
- **G15. Histories beyond the benchmark scale** (T52), about 100,000 commits, are not measured.
- **G16. The watchdog** (T57). A Git command that keeps printing is never stopped by it, and a
  process that cannot be killed is left to the operating system after 30 seconds.

**The code and the build**

- **G17. No fuzzing** (T59). The Git output parsers are tested with hand-written cases only; the
  settings parser has one repeatable random test.
- **G18. `unsafe` code** (T61), Rust code outside the language's memory-safety checks, in the
  watcher, the process tree, `git/repo.rs` and the title bar, was not reviewed for this model.
- **G19. Accessibility** (T75). What the interface library's accessibility support exposes of the
  window's text to other programs was not examined.
- **G20. Network claims** (T74) rest on reading the code and the dependency list, not on watching
  the installed application's traffic.
- **G21. Supply chain** (T77 to T82). The installers are unsigned, the Mac app has no hardened
  runtime, the installer build uses actions pinned by tag, runner images and Inno Setup are not
  pinned, and no tool checks the Rust libraries for known vulnerabilities. See
  [Releases and supply chain](releases-and-supply-chain.md).

## How to read the status

The three security pages use the same words. Each row has one status: what gitMedussa does about
the threat, then what backs that statement.

What gitMedussa does:

| Word | Meaning |
| --- | --- |
| Defended | The code has a defence against it. |
| Not reachable | gitMedussa never runs the Git command, or the form of it, that would do it, so the threat does not arise. For example, it runs `status` only in a machine-readable format, for which Git makes no submodule summary (T20), and only built-in commands, which an alias cannot replace (T19). |
| Not defended | The code does nothing against it. "By decision" or "by design" means the maintainer chose this; otherwise nobody has accepted it. |
| Unknown | Not established either way. |

What backs it:

| Word | Meaning |
| --- | --- |
| Tested | A test in the repository checks it and fails if it breaks. For a trap, the test also shows plain Git falling into it. CI runs the tests on pull requests to `main` and on iteration branches; no test was run for these pages. |
| Tested only that nothing starts | A test sets up the trap and sees no program start, but does not show that Git would have started it for gitMedussa's own command. For some rows Git would not start it anyway. |
| Read in the code | The author read the code that does it, or the code that is missing. No test checks it. |
| Searched | A search of the code or of the dependency list found no match. That shows absence of a name, not proof. |
| Not verified | Nobody checked it for these pages, or it rests on Git's documentation only. |

A few more words used below:

- **Armed**, or **set up as a trap**: a test repository is given a setting that names a small trap
  program, which leaves a mark if Git runs it.
- **Typed run**: one of the fixed Git commands in gitMedussa's code. Nothing else in the program
  can build a Git command.
- **A1 to A6**: the attackers in [Attackers](#attackers).

## Scope and assets

**In scope.** gitMedussa 0.5.1 on macOS (Apple Silicon) and Windows (x64, ARM64): opening a
repository, reading it with Git, reading its working files, drawing what it finds, the settings
file, the installers and how they are built and published.

**Out of scope.** The Git program itself, the operating system, the code of GPUI (the
user-interface library, from the Zed editor project, that draws the windows) beyond the points
named below, and anything gitMedussa does not do in 0.5.1: it writes nothing to a repository and
uses no network.

**Assets**, the things worth protecting:

1. **Your computer**: no program a repository names should run.
2. **Your repositories**: none should change because you looked at it.
3. **Your files outside the repository**: gitMedussa should not read them on a repository's
   behalf, beyond what Git itself reads.
4. **Your credentials and network**: nothing should be sent anywhere.
5. **What you see**: names, messages and diffs should not mislead you about what is in the
   repository.
6. **gitMedussa's availability**: a repository should not be able to make it unusable.
7. **The program you install**: it should be the one built from the published source.

## Trust boundaries

```mermaid
flowchart LR
    user(["You"])
    subgraph pc ["Your computer"]
        app["gitMedussa"]
        gitbin["git program on PATH"]
        git["Git processes"]
        settings[("Settings folder")]
        home[("Your Git config and other folders")]
        sys["Operating system"]
        subgraph untrusted ["Untrusted"]
            repo[("Repository")]
        end
    end
    net(("Network"))

    user -->|"clicks, keys"| app
    app -.->|"finds"| gitbin
    gitbin -->|"runs as"| git
    app -->|"fixed commands, cleaned environment"| git
    git -->|"output"| app
    git -->|"reads"| repo
    git -->|"reads"| home
    app -->|"reads working files"| repo
    app -->|"reads, writes"| settings
    sys -->|"file change events"| app
    app -->|"draws, copies, About links"| sys
    sys -->|"gitMedussa's only request: the About link, in your browser"| net
    git -.->|"blocked"| net
```

The boundary that matters most is the repository: everything in it is treated as untrusted input,
to Git and to gitMedussa. Git also reads your own global configuration, and folders that the
repository's configuration names (included files, alternates, `core.worktree`, `.git` files).
The `git` program, the operating system and your own environment are trusted, so a harmful `git`
earlier on your `PATH` is out of scope (T70). The settings folder is trusted as yours. The
operating system may make its own network connections; the diagram shows only gitMedussa's.

## Attackers

**Considered:**

| Attacker | What they control | Example |
| --- | --- | --- |
| A1. Committed content | What a clone gives you: tracked files, `.gitattributes`, `.gitmodules`, file names, branch and tag names, commit messages, author names | You clone a public repository and open it |
| A2. A Git folder someone else prepared | Everything A1 has, plus the repository's own `config`, hooks folder, `info/attributes`, `objects/info/alternates`, packed refs, replace refs | You unpack an archive or open a shared folder that someone else prepared |
| A3. A hostile file or commit in a repository you trust | Content only, like A1, inside a project you work on | A contributor's commit with a crafted file name or message |
| A4. A local process or user with access to your files | Your settings folder, your environment, your `PATH`, files while they are read | Malware running as you, or another account with write access to a shared folder |
| A5. A tampered download | The installer file you run | A changed file on a mirror, or a changed release |
| A6. A compromised dependency or build | A Rust library (crate), GPUI, a GitHub Action, a build machine image | A harmful library version or action tag |

Most rows about Git configuration need A2. A1 can become A2 in at least one case: a bare
repository inside a clone (T27).

Git's ownership check (`safe.directory`) helps only against a repository owned by another user
account. A repository you cloned or unpacked yourself is owned by you, so the check does not apply
to it.

**Not considered:** someone who controls the `git` program or your operating system; someone with
administrator rights; physical access; a compromised GitHub account of the maintainer (that is A6
in effect, and nothing in the release process would stop it); side channels.

## Git configuration that runs programs

Git can start programs named in its configuration. gitMedussa answers in three layers:

1. **Only fixed commands.** Every Git command is one of the typed runs in the code, and a test
   checks that nothing else in the program starts a process.
2. **Overrides on every command**, such as `--no-pager`, `-c core.fsmonitor=` and
   `-c protocol.allow=never`. A `-c` on the command line beats every configuration file.
3. **Overrides per command**: `--no-ext-diff --no-textconv --submodule=short` on `log` and
   `diff-tree`, `--no-textconv` on `blame`, and every filter switched off for the reads of
   working files.

A few terms: an **external diff** is a program Git runs to compare files; a **text conversion**
(textconv) is a program that turns a file into text before a diff; a **file-system monitor**
(fsmonitor) is a program Git starts to watch for file changes.

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T1. A pager program runs when Git prints | `--no-pager` on every command; the pager variables are removed | Defended. Read in the code; a test pins the option, no test can show a pager starting |
| T2. An external diff runs for the changed files or the history | `--no-ext-diff` on every `log` and `diff-tree`; the variable is removed | Defended. Tested only that nothing starts; Git would not start it for these commands anyway |
| T3. A text conversion runs during blame | `--no-textconv` on `blame` | Defended. Tested |
| T4. A text conversion runs for the changed files or the history | `--no-textconv` on `log` and `diff-tree` | Defended. Tested only that nothing starts; Git would not start it for these commands anyway |
| T5. A filter runs when Git reads a working file | Every filter the configuration defines is switched off before these reads; too many filters, or too long a name, and the read is refused | Defended. Tested |
| T6. A filter is added at the moment gitMedussa reads | Nothing | Not defended. Read in the code |
| T7. A file-system monitor starts | `-c core.fsmonitor=` on every command | Defended. Tested |
| T8. `gpg.program` runs to check a signature | Signature checks are switched off; no format asks for one | Defended. Tested |
| T9. The ssh or x509 signature program runs | As T8 | Defended. Tested only that nothing starts |
| T10. A signing key command runs | No command signs anything | Not reachable. Read in the code |
| T11. A format alias chosen by the repository asks for signatures | Every format is gitMedussa's own, fixed in the code | Defended. Read in the code; a test pins the formats |
| T12. A merge driver runs | No command merges | Not reachable. Tested only that nothing starts |
| T13. A partial clone fetches missing objects over the network | Three network settings on every command forbid it | Defended. Tested, through the engine with `cat-file -p` |
| T14. A transport setting starts SSH, a proxy or a remote helper | No command fetches, pushes or clones; the network settings of T13 apply | Not reachable. Tested only that nothing starts, for three settings |
| T15. A credential helper or password prompt starts | No network, so Git never asks; the prompt variables are removed | Not reachable. Read in the code |
| T16. An editor starts | No command opens an editor; the editor variables are removed | Not reachable. Read in the code |
| T17. A hook runs during the reads of working files | No read writes the index, a ref or a file; Git's optional index refresh is switched off | Defended. Tested; the control shows that at least one hook ran, not each |
| T18. A hook runs during the other commands | No command writes the index, a ref or a file; Git's optional index refresh is switched off | Defended. Read in the code; a test shows no index write |
| T19. An alias replaces a Git command | Every command is a built-in one, which Git's documentation says an alias cannot hide | Not reachable. Not verified: from Git's documentation, no test |
| T20. `status` starts a submodule summary | The reads use a format for which Git's documentation says no summary is made | Not reachable. Not verified: from Git's documentation, no test |
| T21. A tool setting (difftool, mergetool, browser and others) runs a program | Only commands gitMedussa never runs read these settings | Not reachable. Read in the code |
| T22. A server-side or maintenance setting runs a program or rewrites the repository | Only commands gitMedussa never runs read these settings | Not reachable. Read in the code |

Committed content (A1) can choose a filter, a text conversion or a merge driver through
`.gitattributes`, but cannot define the program: that needs configuration (A2, or your own). The
rows above cover both halves. Reading attributes runs nothing.

## Submodules

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T23. A submodule's configuration runs a program during `status` | `--ignore-submodules=dirty` keeps Git from running inside it | Defended. Tested only that nothing starts |
| T24. A submodule runs a diff program for the changed files or the history | `--submodule=short` keeps Git from running a diff inside it | Defended. Tested only that nothing starts, for the changed files; the history is not tested with a submodule |
| T25. A submodule runs a program during the file history or blame | The file history uses the options of T24; nothing specific for blame | Unknown. Not verified; no test with a submodule |

## Repository location and ownership

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T26. A repository owned by another user account is trusted | Git's ownership check runs when the repository is opened; a refused repository is not opened. Needs a Git that has the check | Defended. Tested, on a Git that has the check |
| T27. A bare repository inside a clone gives Git the clone's configuration | Nothing specific; the overrides on every command still apply | Not defended. Read in the code |
| T28. A `.git` file or a linked worktree's shared folder names another repository on your disk | Followed, as Git does; reading only | Not defended. Tested that it is followed, as a feature |
| T29. `core.worktree` sends the reads to another folder | The working folder is pinned, and files are read only if it belongs to this repository | Defended. Tested |
| T30. `core.worktree` names a folder above, which points back at this repository | The check of T29 passes, and files there are read | Not defended. Read in the code |
| T31. Alternates make objects from another folder appear | Nothing; reading only | Not defended. Read in the code |
| T32. The configuration names files outside the repository | Git reads them; nothing runs | Not defended. Tested that nothing runs |
| T33. A committed `.mailmap` changes the names in blame | Nothing; the history shows the recorded names | Not defended. Read in the code |
| T34. Replace refs or grafts change the history shown | Nothing; Git applies them, as for your own Git | Not defended. Read in the code |
| T35. A SHA-256 repository is misread | Refused at open | Defended. Tested |

## Names and paths on Git command lines

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T36. A branch, tag or remote named like an option | Names are checked and placed where Git cannot read them as options | Defended. Tested |
| T37. A file name like an option or a pattern | Paths are passed so that Git reads them literally | Defended. Tested |
| T38. A path for file history or blame that is not one file name | Refused before Git starts | Defended. Tested |

## Working files read by gitMedussa itself

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T39. A symbolic link or `..` leads outside the repository | Refused; links are never followed | Defended. Tested, on Unix |
| T40. A Windows junction leads outside the repository | Refused by the way the file is opened | Defended. Read in the code; no test on Windows |
| T41. A folder is swapped for a link between the check and the open | Nothing | Not defended. Read in the code |
| T42. A named pipe in place of a file blocks the read | Only regular files are opened | Defended. Tested, on Unix |
| T43. A huge or growing file fills memory | Reads stop at a cap | Defended. Tested |

## Text shown in the interface

There is no terminal in gitMedussa's window, so terminal escape sequences in a message or a file
name are not read as commands.

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T44. Control or reversing characters make code in a diff read differently | Made visible, in the diff body and the File view body only | Defended. Tested |
| T45. Zero-width characters hide a difference in a diff | Shown as they are | Not defended. Tested |
| T46. The same characters in messages, names and lists mislead | Shown as they are | Not defended. Read in the code |
| T47. Right-to-left text is ordered unexpectedly | Not examined | Unknown. Not verified |
| T48. A copied file path runs a command when pasted into a terminal | Copied as it is | Not defended. Read in the code |

## Resource exhaustion

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T49. Huge files and diffs | Not loaded above 20,000 lines or 5 MiB until you ask; hard limits above that | Defended. Tested |
| T50. Very long lines | At most 4,096 bytes of a line are drawn | Defended. Tested |
| T51. Huge commit fields | Cut at fixed sizes | Defended. Tested |
| T52. Histories beyond about 100,000 commits | Streamed; not measured beyond that | Unknown. Not verified beyond the benchmark |
| T53. Millions of refs, a huge configuration | Read whole into memory | Not defended. Read in the code |
| T54. A commit that changes a huge number of files | No cap on the number of files | Not defended. Read in the code |
| T55. Objects that expand hugely | The size is asked first; large objects are not read | Defended. Read in the code |
| T56. Endless error output from Git | Only the first 16 KiB is kept | Defended. Tested |
| T57. A Git command stops answering | Asks you after 30 seconds, or stops a refresh after 45; its child processes end too | Defended. Tested |
| T58. A storm of file changes | Changes are merged; memory stays bounded | Defended. Read in the code; no flood test |

## Parser robustness

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T59. Malformed Git output | Reported as unreadable, not a crash | Defended. Tested, by examples only |
| T60. Text that is not UTF-8 | Decoded with replacement characters | Defended. Tested |
| T61. `unsafe` code has a memory error | Not reviewed | Unknown. Not verified |

## The settings file as input

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T62. A damaged, huge or hostile settings file | Moved aside, never overwritten; damaged lines skipped | Defended. Tested |
| T63. The settings file names a folder of an attacker's choice | Opened like any repository | Not defended. Read in the code; outside this model's defences |

## Environment inherited by Git

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T64. `GIT_*` variables redirect or reconfigure Git | Every `GIT_*` variable, and five others, removed | Defended. Tested |
| T65. That removal also drops your own `GIT_CEILING_DIRECTORIES` | Removed with the rest | Not defended. Read in the code |
| T66. Variables kept on purpose (`HOME`, `PATH`, loader and proxy variables) | Passed to Git, as your own setup | Not defended, by decision. Read in the code |
| T67. Your global Git configuration names programs | The overrides on every command beat it | Defended. Read in the code; a test pins the overrides |
| T68. Your trace settings make Git write trace files | Nothing; your configuration | Not defended. Not verified: from Git's documentation |

## Which `git` runs

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T69. A `git` inside the repository or the current folder | Only absolute folders on `PATH` are searched, each time a repository is opened | Defended. Tested |
| T70. A harmful `git` earlier on your `PATH` | Nothing; your `PATH` is trusted | Not defended. Read in the code; outside this model's defences |
| T71. On macOS, started from the Finder, Apple's Git is used | As designed | Not defended, by design. Read in the code |
| T72. On Windows, Git starts in a folder the repository controls | Git is started by its absolute path; Git for Windows' own lookup not examined | Unknown. Not verified |
| T73. Benchmark mode runs `ps` from your `PATH` | Only in the mode you start | Not defended. Read in the code |

## The network

The network use of Git itself is in T13 and T14.

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T74. gitMedussa's own code reaches the network | No network code, and no network library in the release builds | Defended. Searched |
| T75. The accessibility support exposes window text to other programs | Not switched off | Unknown. Not verified |
| T76. Screen capture is built in | The pinned GPUI has no such feature | Defended. Searched |

## Installers and updates

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T77. A tampered installer | Unsigned; a `SHA256SUMS` file published beside it | Not defended, by decision: releases are unsigned. Read in the code |
| T78. Another program changes or inspects the running Mac app | No hardened runtime, no sandbox | Not defended. Read in the code |
| T79. A fake update | There is no update mechanism | Not reachable: there is none. Searched |

## Dependencies and the build

| Threat | What gitMedussa does | Status and evidence |
| --- | --- | --- |
| T80. A harmful or vulnerable Rust library | Versions locked; no vulnerability check in CI | Not defended. Read in the code |
| T81. A GitHub Action is moved to new code | The installer build uses actions pinned by tag | Not defended. Read in the code |
| T82. The build machines or tools are changed | GitHub's machine images and Inno Setup are not pinned | Not defended. Read in the code |

The evidence for every row, what the code does in detail, the tests by name, how this list was
made and how to run the tests yourself are in
[Threat model: the evidence](threat-model-evidence.md).
