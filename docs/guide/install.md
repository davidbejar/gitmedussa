# Install gitMedussa

How to download gitMedussa, check the download, install it on macOS or Windows, open it the first
time, update it and remove it. gitMedussa is free and open source (GPL-3.0-only), with no account
and no paid tier.

## What you need

| | macOS | Windows |
|---|---|---|
| Computer | A Mac with Apple Silicon. Intel Macs are not supported. | A PC with an x64 or an ARM64 processor |
| System | macOS 27 or later | Windows; the project has not set a minimum version |
| Git | Git 2.31.0 or newer, installed separately | Git 2.31.0 or newer, installed separately |

gitMedussa does not include Git: it uses the Git already on your computer for all its Git work. To
see which version you have, run `git --version` in a terminal.

### How gitMedussa finds Git

gitMedussa looks for the `git` program when it starts. There is no setting to point it elsewhere.

1. It looks in the folders of the `PATH` environment variable, in order, and takes the first `git`
   it finds. Relative folders in `PATH` are skipped, so a `git` inside the folder you are in is
   never picked.
2. On Windows, when `PATH` has none, it looks where the Git for Windows installer puts it:
   `Git\cmd\git.exe` under `%ProgramW6432%`, `%ProgramFiles%`, `%ProgramFiles(x86)%`, and
   `%LOCALAPPDATA%\Programs` for a per-user install.

!!! note "On a Mac, the Dock and Finder use Apple's Git"
    An app started from the Dock, Launchpad or the Finder gets macOS's short system `PATH`, so
    gitMedussa finds Apple's `/usr/bin/git`, not a Git installed with a package manager such as
    Homebrew. Apple's `/usr/bin/git` works only once Apple's command line developer tools are
    installed; without them gitMedussa reports that Git was not found. Started from a terminal,
    gitMedussa uses the terminal's `PATH`.

If Git cannot be used, gitMedussa says so in its window:

- **Git was not found on this computer**: install Git, then open gitMedussa again.
- **Git is too old**, with a line such as "Git 2.30.0 is installed, but gitMedussa needs Git
  2.31.0 or newer. Update Git and try again."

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

To see which processor a Windows PC has, open **Settings > System > About** and read
**System type**.

This guide describes version 0.5.1.

## Check the download

This step is optional. It proves that the file you downloaded is the one the release published.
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

    In PowerShell, in the folder that holds both files (usually Downloads). Write the installer's
    real name in place of `gitmedussa-<version>-windows-x64-setup.exe`, and `windows-arm64` in
    place of `windows-x64` if that is the one you downloaded:

    ```powershell
    cd $HOME\Downloads
    (Get-FileHash .\gitmedussa-<version>-windows-x64-setup.exe -Algorithm SHA256).Hash.ToLower()
    Select-String -Path .\SHA256SUMS -Pattern "windows-x64"
    ```

    The first command prints the file's checksum. The second prints the line of `SHA256SUMS` for
    that installer. The long string of letters and digits must be the same in both. If it is not,
    delete the file and download it again.

## Install and open it the first time

The installers are **unsigned**. A signature from a registered publisher is what macOS and Windows
use to recognise an app's maker; gitMedussa does not have one yet, so both systems warn the first
time. Nothing is wrong with the file: the system simply has no publisher to check it against.
Checking the download as shown above is how you can be sure of it.

=== "macOS"

    The Mac app carries only an "ad-hoc" signature, which Apple Silicon needs to run any program.
    It is not signed with an Apple Developer ID and not notarised by Apple, so macOS refuses to
    open it until you allow it once.

    1. Open the downloaded `.dmg` file.
    2. Drag **gitMedussa** onto the **Applications** folder shown beside it.
    3. Open gitMedussa from Applications. macOS refuses to open it: close the message.
    4. Open **System Settings**, then **Privacy & Security**. Scroll down to the Security section
       and click **Open Anyway** next to the message about gitMedussa.
    5. Confirm with your password, then click **Open**.

    From then on gitMedussa opens normally.

    These steps follow Apple's support page "Safely open apps on your Mac". The project has not
    checked the exact wording of the messages on macOS 27.

=== "Windows"

    1. Run the setup file you downloaded.
    2. If SmartScreen shows "Windows protected your PC", click **More info**, then **Run anyway**.
    3. Follow the setup. It installs gitMedussa for your user account only and needs no
       administrator rights. At the end you can tick **Start gitMedussa**.

    Setup puts gitMedussa in `%LOCALAPPDATA%\Programs\gitMedussa`, adds it to the Start menu, and
    adds an entry to **Installed apps** in Settings.

    !!! warning "When Windows does not let it run"
        - If **Smart App Control** is on, Windows blocks unsigned installers such as this one and
          offers no "Run anyway".
        - On a PC managed by a company, an administrator may block the installer.

    The button names above come from articles about SmartScreen; the project has not checked
    them on a Windows PC.

## Update to a new version

Your tabs and choices are kept in a separate settings file, so they carry over to the new version.

=== "macOS"

    Quit gitMedussa. Download the new `.dmg`, open it and drag **gitMedussa** onto
    **Applications**, replacing the old copy. If macOS refuses to open the new copy, follow the
    first-launch steps above again.

=== "Windows"

    Download and run the new setup file. It replaces the installed version.

## Uninstall

=== "macOS"

    Quit gitMedussa and drag **gitMedussa** from Applications to the Trash.

=== "Windows"

    Open **Settings > Apps > Installed apps**, find **gitMedussa** and choose **Uninstall**.

The settings file is not part of the installation and stays behind. Delete its folder by hand if
you want it gone (see below).

## Where gitMedussa keeps its files

| What | macOS | Windows |
|---|---|---|
| The program | `/Applications/gitMedussa.app` (or wherever you dragged it) | `%LOCALAPPDATA%\Programs\gitMedussa` |
| Settings: tabs, recent repositories, layout and view choices | `~/Library/Application Support/gitMedussa/settings.txt` | `%APPDATA%\gitMedussa\settings.txt` |
| Backups of a settings file that could not be read | `settings.txt.unreadable-` and a date, in the same folder (the five newest are kept) | the same |

That is all. gitMedussa keeps no log file, no cache and no session file on disk, and writes
nothing inside your repositories. More about the settings file is in [Settings](settings.md).
