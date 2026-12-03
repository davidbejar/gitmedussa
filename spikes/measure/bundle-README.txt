gitMedussa toolkit measurement kit for Windows
==============================================

This folder measures two throwaway probes (GPUI and Slint) on this machine. It was built by the
GitHub workflow "Spike bundle"; it holds everything needed, nothing has to be installed except
Git for Windows if you want the Git part.

1. Copy this whole folder to the LOCAL disk of the Windows machine, for example to
       C:\gitmedussa-probe
   Do not run it from a Parallels shared folder, \\Mac\... or \\psf\... or any network drive: the
   script refuses, because loading programs over a share gives wrong start-up times. (Do not use
   the Desktop either if it is redirected to the Mac.)

2. Optional but wanted: install Git for Windows (https://git-scm.com/download/win), so the script
   can also measure what starting git costs. Without it the script says so and carries on.

3. Open Windows PowerShell (not as administrator) in that folder and start the measurement:
       cd C:\gitmedussa-probe
       powershell -ExecutionPolicy Bypass -File .\measure-windows.ps1
   The "-ExecutionPolicy Bypass" only applies to this one command. It prints what it will do and
   how long it takes (about 40 minutes), and waits for Enter. While it runs: do not touch the
   keyboard or mouse, do not lock the screen, keep the display on (in a virtual machine: keep its
   window visible and the VM awake), close other programs.
   For a short check that everything works first: add  -Quick  (a few minutes, not for results).

4. When it ends it prints "BRING BACK THIS ZIP". The zip is next to the script
   (windows-<arch>-<date>-<time>.zip). Copy that zip back to the Mac.

5. The hands-on check (drag a row, right-click menu, file drop, look) is in CHECKLIST.md. To open a
   probe for it:
       powershell -ExecutionPolicy Bypass -File .\run-windows.ps1 gpui
       powershell -ExecutionPolicy Bypass -File .\run-windows.ps1 slint

Cold start (optional): restart Windows, log in, wait two minutes without opening anything, then run
       powershell -ExecutionPolicy Bypass -File .\measure-windows.ps1 -Cold
   as the first thing, and bring back that zip too. Repeat a few times, alternating
   -First gpui and -First slint.

Numbers from a virtual machine are indicative only.
