# ADR-0037: Build the Windows installers with Inno Setup 6

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-03 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Release |
| Applies from | Iteration 0 |

This record builds the Windows installers with Inno Setup 6. It was chosen by iteration 0's packaging package and is in use, awaiting the maintainer's confirmation.

## Context

Every iteration ships a Windows installer for x64 and for ARM64 ([ADR-0028](0028-ship-installers-from-every-iteration.md)). Iteration 0's package d compared installer technologies, with Windows ARM64 support marked TO VERIFY.

## Options considered

From the comparison in [Packaging: dmg and Windows installers](../../development/packaging.md):

- **Inno Setup 6.** For: installs ARM64 files natively; preinstalled on both `windows-latest` and `windows-11-arm` runners; one script for both architectures; 4.0 to 4.2 MB results. Against: the setup stub itself is 32-bit x86 and runs under emulation on ARM64.
- **WiX (MSI).** For: a real MSI, useful for managed deployment. Against: WiX 3.14 only on `windows-latest`, not on ARM; v4 needs a .NET tool install.
- **NSIS.** Against: the installer is x86; ARM64 is not an official target; not listed on `windows-latest`.
- **MSIX.** Against: unsigned MSIX cannot be installed normally.

## Decision

From the old "Open" list:

> Windows installer technology: Inno Setup 6, chosen by package d and in use, awaiting the maintainer's confirmation.

## Consequences

- The ARM64 setup installs and uninstalls on a native ARM64 CI runner.

## As built

[`packaging/windows/gitmedussa.iss`](https://github.com/davidbejar/gitmedussa/blob/main/packaging/windows/gitmedussa.iss); see [Packaging: dmg and Windows installers](../../development/packaging.md).

## Related

- [ADR-0028](0028-ship-installers-from-every-iteration.md).

Moved from the old decisions file: Open list, "Windows installer technology". The [source map](source-map.md) lists where every part of that file went.
