# Install gitMedussa

This page tells you how to download gitMedussa, check the download, install it on macOS or Windows,
and update or remove it. It describes version 0.5.1 and is for anyone who has just found
gitMedussa or is deciding whether to try it.

## What gitMedussa is, and what it is not

gitMedussa is a read-only Git history viewer for Apple Silicon Macs and Windows PCs. It shows a
repository's commit graph, the details and diffs of each commit, your uncommitted changes, and the
history and blame of a file, with several repositories open in tabs.

- **It cannot change a repository.** Version 0.5.1 cannot commit, stage, check out, fetch, pull or
  push. This is its main limit today.
- **That also makes it safe.** Nothing you do in gitMedussa can change or damage a repository, so
  you can open any repository and explore it.
- **Linux is not supported.**

gitMedussa is free and open source (GPL-3.0-only), with no account and no paid tier. Every limit
is listed in [What is not there yet](limits.md).

## What you need

| Item | macOS | Windows |
|---|---|---|
| Computer | A Mac with Apple Silicon. Intel Macs are not supported. | A PC with an x64 or an ARM64 processor |
| System | macOS 27 or later | Windows; the project has not set a minimum version |
| Git | Git 2.31.0 or newer, installed separately | Git 2.31.0 or newer, installed separately |

gitMedussa does not include Git: it uses the Git already on your computer for all its Git work. To
see which version you have, run `git --version` in a terminal.

!!! note "On a Mac, an app opened from the Dock uses Apple's Git"
    A Mac app started from the Dock, Launchpad or the macOS Finder gets the system's short `PATH`.
    gitMedussa therefore finds Apple's `/usr/bin/git`, not a Git installed with a package manager
    such as Homebrew. Apple's `/usr/bin/git` works only once Apple's command line developer tools
    are installed; without them gitMedussa reports that Git was not found. Started from a
    terminal, gitMedussa uses the terminal's `PATH`.

If gitMedussa says that Git was not found or is too old, see
[When Git is not found](#when-git-is-not-found) at the end of this page.

!!! warning "Windows has been tried less than macOS"
    - Version 0.5.1 was built for Windows x64 and ARM64, and its automatic tests ran there.
    - Nothing added in 0.5.0 or 0.5.1 has been tried by hand on Windows, apart from the dark title
      bar. That includes the file history and blame, the resizable panels and their shortcuts.
    - Earlier versions were tried by hand on Windows: on 2026-12-04 an early build installed and
      started on Windows ARM64, and its welcome screen, its folder picker and its "Git was not
      found" message worked; on 2026-12-10 a development build opened a repository of 1,334
      commits; on 2026-12-11 the search and the tab names of 0.4.1 worked; on 2026-12-12 the dark
      title bar of 0.5.0 was seen.
    - The speed and memory figures were measured on a Mac only.

## Download

Download from the project's [Releases page](https://github.com/davidbejar/gitmedussa/releases) and
take the newest release at the top. Releases before version 1.0.0 are marked **Pre-release**, so
GitHub shows no "Latest" release yet. Each release has four files, where `<version>` is the
release's number, such as `0.5.1`:

| File | For |
|---|---|
| `gitmedussa-<version>-macos-arm64.dmg` | A Mac with Apple Silicon |
| `gitmedussa-<version>-windows-x64-setup.exe` | A Windows PC with an Intel or AMD processor (x64) |
| `gitmedussa-<version>-windows-arm64-setup.exe` | A Windows PC with an ARM64 processor |
| `SHA256SUMS` | The checksums of the three installers, to check your download |

## Check the download

This step is optional. It proves that the file you downloaded is the one the release published,
undamaged. It does not prove who published it: `SHA256SUMS` comes from the same release page. If
you need that assurance, build gitMedussa from its source code instead (see
[Build](../development/build.md)).

Put `SHA256SUMS` in the same folder as the installer, then:

=== "macOS"

    In Terminal, in the folder that holds both files (usually Downloads):

    ```sh
    cd ~/Downloads
    shasum -a 256 -c --ignore-missing SHA256SUMS
    ```

    It prints the installer's name followed by `: OK` when the file is intact. Any other answer
    means the file is damaged or not the published one: delete it and download it again.

=== "Windows"

    In PowerShell, in the folder that holds both files (usually Downloads):

    ```powershell
    cd $HOME\Downloads
    $file = Get-ChildItem .\gitmedussa-*-windows-x64-setup.exe | Sort-Object LastWriteTime | Select-Object -Last 1
    $hash = (Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLower()
    (Get-Content .\SHA256SUMS) -contains "$hash  $($file.Name)"
    ```

    It checks the newest x64 installer in the folder and prints `True` when it matches the
    release's checksum. For the ARM64 installer, write `windows-arm64` in place of `windows-x64`.
    If it prints `False`, delete the installer and download it again, together with the
    `SHA256SUMS` of the same release.

## Install and open it the first time

The installers are **unsigned**. macOS and Windows recognise an app's maker by a signature from a
registered publisher. gitMedussa has none yet, so both systems warn you the first time. The warning
means the system cannot tell who made the app; it does not mean the file is damaged.

=== "macOS"

    The Mac app carries only an "ad-hoc" signature, which Apple Silicon needs to run any program.
    It is not signed with an Apple Developer ID and not notarised by Apple, so macOS refuses to
    open it until you allow it once.

    1. Open the downloaded `.dmg` file.
    2. Drag **gitMedussa** onto the **Applications** folder shown beside it.
    3. Open gitMedussa from Applications. macOS refuses to open it: close the message.
    4. Open **System Settings**, then **Privacy & Security**. Scroll down to the Security section
       and click **Open Anyway** next to the message about gitMedussa.
    5. Confirm, then click **Open**.

    From then on gitMedussa opens normally.

    These steps follow Apple's support page "Safely open apps on your Mac". The project has not
    checked the exact wording of the messages on macOS 27.

=== "Windows"

    1. Run the setup file you downloaded.
    2. If SmartScreen shows "Windows protected your PC", click **More info**, then **Run anyway**.
    3. Follow the setup. It installs gitMedussa for your user account only and needs no
       administrator rights. Its last page offers to **Start gitMedussa**.

    Setup puts gitMedussa in `%LOCALAPPDATA%\Programs\gitMedussa`, adds it to the Start menu, and
    adds an entry to the list of installed apps in Windows Settings.

    !!! warning "When Windows does not let it run"
        - If **Smart App Control** is on, Windows blocks unsigned installers such as this one and
          offers no "Run anyway".
        - On a PC managed by a company, an administrator may block the installer.

    The button names above come from articles about SmartScreen; the project has not checked
    them on a Windows PC.

## Update to a new version

Your tabs and choices are kept in a separate settings file, so they carry over to the new version.

=== "macOS"

    Quit gitMedussa, then install the new `.dmg` as above, replacing the copy in Applications.
    If macOS refuses to open the new copy, follow the first-launch steps above again.

=== "Windows"

    Download and run the new setup file. It upgrades the installed version in place.

## Uninstall

=== "macOS"

    Quit gitMedussa and drag **gitMedussa** from Applications to the Trash.

=== "Windows"

    Uninstall **gitMedussa** from the list of installed apps in Windows Settings, as for any
    other app. Setup registers it there, with an uninstaller.

The settings file is not part of the installation and stays behind. Delete its folder by hand if
you want it gone (see below).

## Where gitMedussa keeps its files

| What | macOS | Windows |
|---|---|---|
| The program | `/Applications/gitMedussa.app` (or wherever you dragged it) | `%LOCALAPPDATA%\Programs\gitMedussa` |
| Settings: tabs, recent repositories, layout and view choices | `~/Library/Application Support/gitMedussa/settings.txt` | `%APPDATA%\gitMedussa\settings.txt` |
| Backups of a settings file that could not be read | `settings.txt.unreadable-` and a date, in the same folder (the five newest are kept) | the same |

That is all. gitMedussa keeps no log file, no cache and no session file on disk, and writes
nothing inside your repositories. What the settings file holds is in [Settings](settings.md).

## When Git is not found

If Git cannot be used, gitMedussa says so in its window:

- **Git was not found on this computer**: install Git, then open gitMedussa again.
- **Git is too old**, with a line such as "Git 2.30.0 is installed, but gitMedussa needs Git
  2.31.0 or newer. Update Git and try again."

gitMedussa looks for the `git` program when it starts. There is no setting to point it elsewhere.

1. It looks in the folders of the `PATH` environment variable, in order, and takes the first `git`
   it finds. Only absolute folders in `PATH` are searched, so a `git` file in the current folder
   is never used.
2. On Windows, when `PATH` has none, it looks where the Git for Windows installer puts it:
   `Git\cmd\git.exe` under `%ProgramW6432%`, `%ProgramFiles%`, `%ProgramFiles(x86)%`, and
   `%LOCALAPPDATA%\Programs` for a per-user install.

On a Mac, remember that an app opened from the Dock uses the system's short `PATH` (see the note
under [What you need](#what-you-need)).
