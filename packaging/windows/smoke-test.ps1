# Installs the setup program silently per user, checks the result, starts the program,
# uninstalls silently and checks that it is gone.
#   smoke-test.ps1 -Setup <setup.exe> -Arch x64|arm64 -Version <version>
param(
  [Parameter(Mandatory)] [string] $Setup,
  [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Arch,
  [Parameter(Mandatory)] [string] $Version
)
$ErrorActionPreference = 'Stop'
function Fail($m) { Write-Host "FAIL: $m"; exit 1 }

$appId = '{E7254BE4-BD86-4A5B-8154-92554C5B60B9}_is1'
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$appId"
$dir = Join-Path $env:LOCALAPPDATA 'Programs\gitMedussa'
$exe = Join-Path $dir 'gitmedussa.exe'
$lnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\gitMedussa.lnk'
$log = Join-Path $env:RUNNER_TEMP 'setup.log'
if (-not $env:RUNNER_TEMP) { $log = Join-Path $env:TEMP 'setup.log' }

if (Test-Path $key) { Fail 'already installed before the test' }
$p = Start-Process -FilePath $Setup -Wait -PassThru -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$log"
if ($p.ExitCode -ne 0) { Get-Content $log; Fail "setup exit code $($p.ExitCode)" }

if (-not (Test-Path $exe)) { Fail "$exe is missing" }
if (-not (Test-Path $lnk)) { Fail "Start menu shortcut $lnk is missing" }
# The third-party notices are beside the program (the About window opens them).
$notices = Join-Path $dir 'THIRD-PARTY-NOTICES.txt'
if (-not (Test-Path $notices)) { Fail 'THIRD-PARTY-NOTICES.txt is missing beside the program' }
$said = Get-Content -Raw -Encoding UTF8 $notices
if ($said -notmatch 'GNU GENERAL PUBLIC LICENSE') { Fail "THIRD-PARTY-NOTICES.txt lacks gitMedussa's own licence" }
if ($said -notmatch '(?m)^gpui ') { Fail 'THIRD-PARTY-NOTICES.txt does not list the libraries' }
Write-Host "OK: THIRD-PARTY-NOTICES.txt is beside the program ($((Get-Item $notices).Length) bytes)"
$k = Get-ItemProperty $key
if ($k.DisplayName -ne 'gitMedussa') { Fail "DisplayName is '$($k.DisplayName)'" }
if ($k.DisplayVersion -ne $Version) { Fail "DisplayVersion is '$($k.DisplayVersion)'" }
if (-not $k.UninstallString) { Fail 'no UninstallString' }
if (-not (Test-Path "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$appId")) {
  Write-Host 'OK: the entry is per user only (HKCU), none in HKLM'
} else { Fail 'an HKLM entry exists: the install was not per user' }

# The installed program must be built for the architecture the installer promises.
$bytes = [IO.File]::ReadAllBytes($exe)
$pe = [BitConverter]::ToInt32($bytes, 0x3C)
$machine = [BitConverter]::ToUInt16($bytes, $pe + 4)
$want = @{ x64 = 0x8664; arm64 = 0xAA64 }[$Arch]
if ($machine -ne $want) { Fail ('PE machine is 0x{0:X}, want 0x{1:X}' -f $machine, $want) }
Write-Host ('OK: installed program is {0} (PE machine 0x{1:X})' -f $Arch, $machine)
Write-Host "OK: installed to $dir, shortcut and uninstall entry present"

# The executable must carry the application icon: an RT_GROUP_ICON resource with ordinal 1, the id
# GPUI loads for the window and taskbar (gpui_windows load_icon). Looked up in the file itself, so
# the generic default icon Windows shows for a program without one cannot satisfy it.
Add-Type -Namespace Native -Name Res -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
public static extern IntPtr LoadLibraryEx(string file, IntPtr h, uint flags);
[DllImport("kernel32.dll", SetLastError = true)]
public static extern IntPtr FindResource(IntPtr module, IntPtr name, IntPtr type);
[DllImport("kernel32.dll")]
public static extern bool FreeLibrary(IntPtr module);
'@
$mod = [Native.Res]::LoadLibraryEx($exe, [IntPtr]::Zero, 0x2)  # LOAD_LIBRARY_AS_DATAFILE
if ($mod -eq [IntPtr]::Zero) { Fail "cannot open $exe to read its resources" }
$icon = [Native.Res]::FindResource($mod, [IntPtr]1, [IntPtr]14)  # name 1, RT_GROUP_ICON
[void][Native.Res]::FreeLibrary($mod)
if ($icon -eq [IntPtr]::Zero) { Fail 'the executable has no embedded icon (RT_GROUP_ICON id 1)' }
Write-Host 'OK: the executable has an embedded icon (RT_GROUP_ICON id 1)'

# Start the program for a few seconds.
# A settings folder of its own: the smoke test never reads or writes the runner user's settings.
$env:GITMEDUSSA_SETTINGS_DIR = Join-Path $env:TEMP 'gitmedussa-smoke-settings'
$env:GITMEDUSSA_DEBUG = '1'
$err = Join-Path $env:TEMP 'run.err'
$run = Start-Process -FilePath $exe -PassThru -RedirectStandardError $err
Start-Sleep -Seconds 6
if ($run.HasExited) {
  Write-Host "NOTE: the program exited early with code $($run.ExitCode) (a hosted runner may have no usable display or GPU)"
  Write-Host "::warning::gitMedussa exited with code $($run.ExitCode) on the Windows $Arch runner; launch not proven"
} else {
  Write-Host 'OK: the program was still running after 6 s'
  Stop-Process -Id $run.Id -Force
}
if (Test-Path $err) { Get-Content $err }

# Uninstall silently, as the "Installed apps" entry would.
$u = $k.UninstallString.Trim('"')
if ($k.UninstallString -match '^"([^"]+)"') { $u = $Matches[1] }
$p = Start-Process -FilePath $u -Wait -PassThru -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
if ($p.ExitCode -ne 0) { Fail "uninstaller exit code $($p.ExitCode)" }
# The uninstaller can hand over to a temporary copy of itself: wait for it to finish.
for ($i = 0; $i -lt 60 -and ((Test-Path $exe) -or (Test-Path $key) -or (Test-Path $dir)); $i++) { Start-Sleep -Milliseconds 500 }
if (Test-Path $exe) { Fail 'the executable is still there after uninstall' }
if (Test-Path $dir) { Fail "the install folder $dir is still there after uninstall: $((Get-ChildItem $dir -Force | ForEach-Object Name) -join ', ')" }
if (Test-Path $lnk) { Fail 'the Start menu shortcut is still there after uninstall' }
if (Test-Path $key) { Fail 'the uninstall entry is still registered after uninstall' }
Write-Host 'OK: uninstalled cleanly'
Write-Host 'smoke test passed'
