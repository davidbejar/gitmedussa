# DES-0167: Ask before "Open file" opens a file that may run

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 7 (version 0.7.0) |

This record decides the protection of "Open file" against a file that would run when opened. It is sensitive code.

## Context

"Open file" ([DES-0147](0147-open-file-and-show-in-finder-in-milestone-1.md)) hands a file of the working folder to the system, which may run it. The repository may be one that someone else made ([ADR-0080](../adr/0080-threat-model-for-reading-a-repository.md)).

## Options considered

The other options offered in the question dialog are not recorded here. The maintainer did not take the recommended option on whether to ask.

## Decision

Asked about files that would run, the maintainer chose "Ask before opening such a file": a dialog names the file, says that it may run, and asks for confirmation each time.

Asked which files get the dialog, the maintainer chose "A fixed list per system plus the executable bit": one tested table. The dialog names the file, and its default button is Cancel.

## Later decision (2027-01-01)

On the width of the list, the maintainer chose "Programs, scripts, installers, shortcuts":

| System | Files that get the dialog, beside those with the executable bit |
|---|---|
| macOS | `.app`, `.command`, `.tool`, `.terminal`, `.workflow`, `.action`, `.scpt`, `.applescript`, `.pkg`, `.dmg`, `.jar`, and shell or script files (`.sh`, `.zsh`, `.bash`, `.py`, `.rb`, `.pl`) |
| Windows | `.exe`, `.com`, `.scr`, `.msi`, `.msp`, `.bat`, `.cmd`, `.ps1`, `.vbs`, `.vbe`, `.js`, `.jse`, `.wsf`, `.wsh`, `.hta`, `.cpl`, `.lnk`, `.url`, `.reg`, `.jar` |

The exact list is to be one tested table, shown in the guide.

On "Show in Finder" (on Windows "Show in Explorer"), the maintainer chose "No, it never asks": it only reveals the file and runs nothing.

## Consequences

Opening such a file takes one more step, every time. The package that builds it is written by Opus, tests first, and reviewed by a second Opus ([iteration 7](../../project/iterations/iteration-7.md)). The threat model records carry a dated note ([ADR-0070](../adr/0070-never-run-programs-a-repository-names.md), [ADR-0080](../adr/0080-threat-model-for-reading-a-repository.md)).

## As built

Not built. The list is decided (see the later decision above); its table in the code is not written.

## Related

- [DES-0147](0147-open-file-and-show-in-finder-in-milestone-1.md)
- [ADR-0070](../adr/0070-never-run-programs-a-repository-names.md)
- [ADR-0080](../adr/0080-threat-model-for-reading-a-repository.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
