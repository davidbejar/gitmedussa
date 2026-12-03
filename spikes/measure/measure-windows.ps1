<#
.SYNOPSIS
  gitMedussa UI toolkit measurement on Windows: GPUI against Slint, alternating run by run.

.DESCRIPTION
  Run from a folder that holds probe-gpui.exe, probe-slint.exe, probe-fixture.exe, git-cost.exe,
  probe-100k-date.snap, probe-100k-topo.snap and probe-20k.diff. The folder must be on the
  machine's own C: disk (not a network, \\Mac or \\psf path). Windows PowerShell 5.1 or newer,
  no administrator rights, no Python.

  The protocol and the definitions are in spikes/measure/README.md (not repeated here).
  The script runs, per toolkit: 1 warm-up and 10 x startup, 5 x scroll, 3 x scroll-trivial,
  3 x scroll-stream, 3 x diff-scroll, 3 x select-walk, 2 x scroll-topo, 3 x idle (30 s) and
  1 x scroll-300s, alternating the two toolkits run by run. Memory is sampled from outside with
  Get-Process at 25 s of idle and at 15 s and 285 s of the five-minute run.

  Results go to results\windows-<arch>-<timestamp>\ and a zip of that folder next to this
  script. Bring the zip back; the analysis (analyze.py) runs on the Mac.

  Start it with:  powershell -ExecutionPolicy Bypass -File .\measure-windows.ps1

.PARAMETER Quick
  One run of each scenario, 5 s scrolls, no five-minute run. For checking that everything works.

.PARAMETER Cold
  Cold-start run only: one launch of each toolkit with no warm-up. Start it right after a reboot
  (log in, wait two minutes, run this first).

.PARAMETER First
  Which toolkit goes first in the alternation (gpui or slint). Default gpui.

.PARAMETER SkipGit
  Do not generate the repository and do not run git-cost.

.PARAMETER Yes
  Do not wait for Enter before starting (for unattended runs).

.PARAMETER Only
  Run only these scenarios (startup, scroll, scroll-trivial, scroll-stream, diff-scroll,
  select-walk, scroll-topo, idle, scroll-300s). For re-running one scenario or for testing.

.PARAMETER LongSeconds
  Length of the long run in seconds (default 300). For testing the sampling path only: the memory
  samples are then taken at 15 s and LongSeconds - 15 s.
#>
param(
    [switch]$Quick,
    [switch]$Cold,
    [ValidateSet('gpui', 'slint')][string]$First = 'gpui',
    [switch]$SkipGit,
    [switch]$Yes,
    [string[]]$Only = @(),
    [int]$LongSeconds = 300
)

$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding($false)
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

function Stop-Script($msg) {
    Write-Host ''
    Write-Host ('STOP: ' + $msg) -ForegroundColor Red
    exit 1
}

# ---------------------------------------------------------------------------------------------
# 1. Refuse to run from a network or shared path.
# ---------------------------------------------------------------------------------------------
$bad = $false
if ($here.StartsWith('\\')) { $bad = $true }
try {
    $root = [System.IO.Path]::GetPathRoot($here)
    if ($root -and -not $root.StartsWith('\\')) {
        $di = New-Object System.IO.DriveInfo($root)
        if ($di.DriveType -eq [System.IO.DriveType]::Network) { $bad = $true }
    }
} catch { }
if ($here -like '\\psf*') { $bad = $true }
if ($bad) {
    Stop-Script ("This folder is on a network or Parallels shared path:`n  " + $here +
        "`nCopy the whole folder to the local C: disk first, for example to C:\gitmedussa-probe," +
        "`nthen run the script from there. Measuring from a shared folder gives wrong start-up numbers.")
}

# ---------------------------------------------------------------------------------------------
# 2. Files.
# ---------------------------------------------------------------------------------------------
$need = @('probe-gpui.exe', 'probe-slint.exe', 'probe-100k-date.snap', 'probe-100k-topo.snap', 'probe-20k.diff')
if (-not $Cold) { $need += @('probe-fixture.exe', 'git-cost.exe') }
$missing = @()
foreach ($f in $need) { if (-not (Test-Path (Join-Path $here $f))) { $missing += $f } }
if ($missing.Count -gt 0) {
    Stop-Script ('Missing in ' + $here + ': ' + ($missing -join ', '))
}
$snapDate = Join-Path $here 'probe-100k-date.snap'
$snapTopo = Join-Path $here 'probe-100k-topo.snap'
$diffFile = Join-Path $here 'probe-20k.diff'
$exe = @{ gpui = (Join-Path $here 'probe-gpui.exe'); slint = (Join-Path $here 'probe-slint.exe') }

# ---------------------------------------------------------------------------------------------
# 3. Machine facts.
# ---------------------------------------------------------------------------------------------
function Get-Safe($block) { try { & $block } catch { $null } }

$arch = 'unknown'
try {
    $arch = ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture).ToString().ToLower()
} catch {
    if ($env:PROCESSOR_ARCHITEW6432) { $arch = $env:PROCESSOR_ARCHITEW6432.ToLower() } else { $arch = ([string]$env:PROCESSOR_ARCHITECTURE).ToLower() }
}
if ($arch -eq 'amd64') { $arch = 'x64' }
$stamp = Get-Date -Format 'yyyyMMdd-HHmm'
$prefix = 'windows-' + $arch
if ($Cold) { $prefix = $prefix + '-cold' } elseif ($Quick) { $prefix = $prefix + '-quick' }
$resName = $prefix + '-' + $stamp
$resDir = Join-Path (Join-Path $here 'results') $resName
$n = 1
while (Test-Path $resDir) { $n++; $resName = $prefix + '-' + $stamp + '-' + $n; $resDir = Join-Path (Join-Path $here 'results') $resName }
$runsDir = Join-Path $resDir 'runs'
New-Item -ItemType Directory -Force -Path $runsDir | Out-Null
$manifest = Join-Path $resDir 'manifest.jsonl'
[System.IO.File]::WriteAllText($manifest, '', $utf8)

function Get-CpuLoad { Get-Safe { [double](Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average } }

$os = Get-Safe { Get-CimInstance Win32_OperatingSystem }
$cs = Get-Safe { Get-CimInstance Win32_ComputerSystem }
$cpu = Get-Safe { Get-CimInstance Win32_Processor | Select-Object -First 1 }
$vid = Get-Safe { Get-CimInstance Win32_VideoController | Select-Object -First 1 }
$battery = Get-Safe { Get-CimInstance Win32_Battery }
$dpi = Get-Safe { (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -ErrorAction Stop).AppliedDPI }
$scaling = $null
if ($dpi) { $scaling = [math]::Round(100.0 * $dpi / 96.0) }
$isVm = $false
$vmText = ''
if ($cs) { $vmText = ([string]$cs.Manufacturer + ' ' + [string]$cs.Model) }
if ($vmText -match 'Parallels|VMware|VirtualBox|QEMU|Virtual Machine|Microsoft Corporation Virtual|KVM|Xen|Hyper-V') { $isVm = $true }
if ($cs -and $cs.HypervisorPresent) { $isVm = $true }
$defender = 'unknown'
try {
    $mp = Get-MpComputerStatus -ErrorAction Stop
    $defender = 'real-time protection enabled: ' + [string]$mp.RealTimeProtectionEnabled
} catch { }
$gitCmd = Get-Command git -ErrorAction SilentlyContinue
$gitVersion = $null
if ($gitCmd) { $gitVersion = Get-Safe { (& git --version) -join ' ' } }
$powerText = 'no battery reported (mains)'
if ($battery) {
    $powerText = 'battery present, status code ' + [string]$battery.BatteryStatus + ' (2 = on mains, 1 = discharging)'
}
$loadStart = Get-CpuLoad

$fileInfo = @{}
foreach ($f in @('probe-gpui.exe', 'probe-slint.exe', 'probe-fixture.exe', 'git-cost.exe', 'probe-100k-date.snap', 'probe-100k-topo.snap', 'probe-20k.diff')) {
    $p = Join-Path $here $f
    if (Test-Path $p) {
        $fileInfo[$f] = @{
            bytes  = (Get-Item $p).Length
            sha256 = Get-Safe { (Get-FileHash -Algorithm SHA256 -Path $p).Hash }
        }
    }
}

$machine = [ordered]@{
    kind                  = 'windows'
    timestamp             = (Get-Date).ToString('o')
    computer_manufacturer = if ($cs) { [string]$cs.Manufacturer } else { $null }
    computer_model        = if ($cs) { [string]$cs.Model } else { $null }
    is_virtual_machine    = $isVm
    os_caption            = if ($os) { [string]$os.Caption } else { $null }
    os_version            = if ($os) { [string]$os.Version } else { $null }
    os_build              = if ($os) { [string]$os.BuildNumber } else { $null }
    architecture          = $arch
    cpu                   = if ($cpu) { [string]$cpu.Name } else { $null }
    cpu_logical_processors = if ($cs) { [int]$cs.NumberOfLogicalProcessors } else { $null }
    memory_bytes          = if ($cs) { [int64]$cs.TotalPhysicalMemory } else { $null }
    display_adapter       = if ($vid) { [string]$vid.Name } else { $null }
    display_width         = if ($vid) { $vid.CurrentHorizontalResolution } else { $null }
    display_height        = if ($vid) { $vid.CurrentVerticalResolution } else { $null }
    display_refresh_hz    = if ($vid) { $vid.CurrentRefreshRate } else { $null }
    display_scaling_percent = $scaling
    power                 = $powerText
    defender              = $defender
    git_version           = $gitVersion
    cpu_load_percent_start = $loadStart
    memory_tool           = 'Get-Process PrivateMemorySize64 (primary) and WorkingSet64'
    powershell_version    = $PSVersionTable.PSVersion.ToString()
    script_folder         = $here
    quick                 = [bool]$Quick
    cold                  = [bool]$Cold
    files                 = $fileInfo
}

# ---------------------------------------------------------------------------------------------
# 4. Plan.
# ---------------------------------------------------------------------------------------------
$q = [bool]$Quick
$scrollSeconds = if ($q) { 5 } else { 20 }
$idleSeconds = if ($q) { 10 } else { 30 }
$idleSample = $idleSeconds - 5
# name, bench, extra args, repeats, seconds (nominal), snapshot key, sample times, frontmost check
$plan = @()
if ($Cold) {
    $plan += , @('startup', 'startup', @(), 1, 2, 'date', @(), $false)
} else {
    $plan += , @('startup', 'startup', @(), $(if ($q) { 1 } else { 10 }), 2, 'date', @(), $false)
    $plan += , @('scroll', 'scroll', @('--seconds', $scrollSeconds), $(if ($q) { 1 } else { 5 }), ($scrollSeconds + 3), 'date', @(), $true)
    $plan += , @('scroll-trivial', 'scroll', @('--seconds', $scrollSeconds, '--trivial-rows'), $(if ($q) { 1 } else { 3 }), ($scrollSeconds + 3), 'date', @(), $true)
    $plan += , @('scroll-stream', 'scroll-stream', @('--seconds', $scrollSeconds), $(if ($q) { 1 } else { 3 }), ($scrollSeconds + 4), 'date', @(), $true)
    $plan += , @('diff-scroll', 'diff-scroll', @('--seconds', $scrollSeconds), $(if ($q) { 1 } else { 3 }), ($scrollSeconds + 3), 'date', @(), $true)
    $plan += , @('select-walk', 'select-walk', @(), $(if ($q) { 1 } else { 3 }), 8, 'date', @(), $true)
    $plan += , @('scroll-topo', 'scroll', @('--seconds', $scrollSeconds), $(if ($q) { 1 } else { 2 }), ($scrollSeconds + 3), 'topo', @(), $true)
    $plan += , @('idle', 'idle', @('--seconds', $idleSeconds), $(if ($q) { 1 } else { 3 }), ($idleSeconds + 3), 'date', @($idleSample), $false)
    if ((-not $q) -or ($Only -contains 'scroll-300s')) {
        $plan += , @('scroll-300s', 'scroll', @('--seconds', $LongSeconds), 1, ($LongSeconds + 3), 'date', @(15, ($LongSeconds - 15)), $true)
    }
}
if ($Only.Count -gt 0) {
    $filtered = @()
    foreach ($s in $plan) { if ($Only -contains $s[0]) { $filtered += , $s } }
    $plan = $filtered
}
$pause = 3
$secs = 0
foreach ($s in $plan) { $secs += ($s[3] * 2 * ($s[4] + $pause)) }
if (-not $Cold) { $secs += 2 * (2 + $pause) }
$estMin = [math]::Ceiling($secs / 60.0)
$gitPart = (-not $SkipGit) -and $gitCmd -and (-not $Cold)

Write-Host ''
Write-Host 'gitMedussa toolkit measurement, Windows'
Write-Host ('  results folder : ' + $resDir)
Write-Host ('  machine        : ' + $vmText + ' / ' + $machine.os_caption + ' ' + $machine.os_build + ' / ' + $arch + $(if ($isVm) { ' (virtual machine: numbers are indicative only)' } else { '' }))
Write-Host ('  display        : ' + $machine.display_width + 'x' + $machine.display_height + ' at ' + $machine.display_refresh_hz + ' Hz, scaling ' + $scaling + ' %')
Write-Host ('  Defender       : ' + $defender)
Write-Host ('  power          : ' + $powerText)
Write-Host ('  mode           : ' + $(if ($Cold) { 'cold start only' } elseif ($Quick) { 'QUICK (validation, not for results)' } else { 'full' }))
Write-Host ('  estimated time : about ' + $estMin + ' minutes of measuring' + $(if ($gitPart) { ', plus a few minutes for the Git part' } else { '' }))
if (-not $gitCmd -and -not $Cold) {
    Write-Host '  Git            : NOT FOUND on PATH. The git-cost part will be skipped. Install Git for Windows' -ForegroundColor Yellow
    Write-Host '                   (https://git-scm.com/download/win) and run again to include it.' -ForegroundColor Yellow
}
Write-Host ''
Write-Host 'Leave the machine alone while this runs: do not touch the keyboard or mouse, do not lock the'
Write-Host 'screen, keep the display on, close other programs, and do not put another window over the probes.'
if ($isVm) { Write-Host 'In the virtual machine: keep its window visible and the VM display awake.' }
Write-Host ''
if (-not $Yes) { [void](Read-Host 'Press Enter to start (Ctrl+C to cancel)') }

# Written now and rewritten at the end, so that a failure later still leaves it behind.
$machineFile = Join-Path $resDir 'machine.json'
[System.IO.File]::WriteAllText($machineFile, (ConvertTo-Json -InputObject $machine -Depth 6), $utf8)

# ---------------------------------------------------------------------------------------------
# 5. Helpers.
# ---------------------------------------------------------------------------------------------
$fgOk = $false
try {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class GmFg {
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    public static uint ForegroundPid() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return p; }
}
"@
    $fgOk = $true
} catch { }

function Add-Manifest($obj) {
    $line = ConvertTo-Json -InputObject $obj -Compress -Depth 6
    [System.IO.File]::AppendAllText($manifest, $line + "`n", $utf8)
}

function Test-Result($file, $scenarioName) {
    # Returns a reason string if the run is not valid, else $null. Regular expressions on the text:
    # the result files are large and Windows PowerShell 5.1 parses big JSON slowly and with limits.
    if (-not (Test-Path $file)) { return 'no result file (the probe did not start or crashed)' }
    $t = [System.IO.File]::ReadAllText($file)
    if ($t -match '"error"\s*:') { return 'the probe wrote an error result' }
    if ($t -match '"timed_out"\s*:\s*true') { return 'timed out (the window never drew, or was covered)' }
    if ($t -match '"coverage_problem"\s*:\s*true') { return 'coverage problem (window covered, minimised or not visible)' }
    $m = [regex]::Match($t, '"frames"\s*:\s*(\d+)')
    $e = [regex]::Match($t, '"frames_expected"\s*:\s*([0-9.]+)')
    if ($scenarioName -ne 'select-walk' -and $m.Success -and $e.Success) {
        $frames = [double]$m.Groups[1].Value
        $exp = [double]::Parse($e.Groups[1].Value, [System.Globalization.CultureInfo]::InvariantCulture)
        if ($exp -gt 0 -and $frames -lt (0.8 * $exp)) {
            return ('frames ' + $frames + ' below 80 percent of expected ' + $exp)
        }
    }
    return $null
}

$script:didRun = @{ gpui = 0; slint = 0 }
$script:lastStderr = ''

function Invoke-Probe($tk, $name, $bench, $extra, $snapKey, $samples, $checkFg, $index, $attempt, $isWarmup, $phase) {
    $snap = if ($snapKey -eq 'topo') { $snapTopo } else { $snapDate }
    $tag = $tk + '-' + $name + '-' + ('{0:00}' -f $index) + '-a' + $attempt
    if ($isWarmup) { $tag = $tk + '-warmup' }
    $outFile = Join-Path $runsDir ($tag + '.json')
    $argText = '--snapshot "' + $snap + '" --diff "' + $diffFile + '" --bench ' + $bench + ' --out "' + $outFile + '"'
    foreach ($a in $extra) { $argText += (' ' + [string]$a) }
    $secondsArg = 20
    for ($i = 0; $i -lt $extra.Count - 1; $i++) { if ([string]$extra[$i] -eq '--seconds') { $secondsArg = [double]$extra[$i + 1] } }
    $timeoutMs = [int](($secondsArg + 90) * 1000)

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $exe[$tk]
    $psi.WorkingDirectory = $here
    $psi.UseShellExecute = $false
    # The probes write a line to stderr when they cannot run (for example no rendering
    # notifier): capture it instead of letting it spill into this console.
    $psi.RedirectStandardError = $true
    $psi.RedirectStandardOutput = $true
    foreach ($k in @($psi.EnvironmentVariables.Keys)) {
        if ($k -like 'PROBE_*' -or $k -like 'SLINT_*') { $psi.EnvironmentVariables.Remove($k) }
    }
    Start-Sleep -Milliseconds 200
    $epoch = [System.DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    $psi.Arguments = $argText + ' --launch-epoch-ms ' + $epoch
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $p = [System.Diagnostics.Process]::Start($psi)
    $errTask = $p.StandardError.ReadToEndAsync()
    $outTask = $p.StandardOutput.ReadToEndAsync()

    # Events in time order: memory samples and one foreground check.
    $events = @()
    if ($checkFg -and $fgOk) { $events += , @(3.0, 'fg') }
    $k = 0
    foreach ($t in $samples) {
        $lab = 'sample'
        if ($name -eq 'idle') { $lab = 'idle' }
        elseif ($name -eq 'scroll-300s') { if ($k -eq 0) { $lab = 'growth_start' } else { $lab = 'growth_end' } }
        $events += , @([double]$t, 'mem', $lab)
        $k++
    }
    $events = @($events | Sort-Object { $_[0] })
    $mem = @()
    $fgResult = $null
    $timedOut = $false
    foreach ($ev in $events) {
        $wait = [int]($ev[0] * 1000 - $sw.ElapsedMilliseconds)
        if ($wait -gt 0) { if ($p.WaitForExit($wait)) { break } }
        if ($p.HasExited) { break }
        if ($ev[1] -eq 'fg') {
            $fgResult = ([GmFg]::ForegroundPid() -eq [uint32]$p.Id)
        } else {
            $p.Refresh()
            $mem += , @{
                t_s         = [math]::Round($sw.Elapsed.TotalSeconds, 2)
                label       = $ev[2]
                private     = [int64]$p.PrivateMemorySize64
                working_set = [int64]$p.WorkingSet64
            }
        }
    }
    $left = [int]($timeoutMs - $sw.ElapsedMilliseconds)
    if (-not $p.HasExited) {
        if (-not $p.WaitForExit([math]::Max($left, 1000))) {
            $timedOut = $true
            try { $p.Kill() } catch { }
            [void]$p.WaitForExit(5000)
        }
    }
    $wall = $sw.Elapsed.TotalSeconds
    $exit = $null
    try { $exit = $p.ExitCode } catch { }
    $errText = ''
    try { if ($errTask.Wait(3000)) { $errText = [string]$errTask.Result } } catch { }
    if ($errText.Length -gt 400) { $errText = $errText.Substring(0, 400) }
    $errText = ($errText -replace '[\r\n]+', ' ').Trim()
    $reason = Test-Result $outFile $name
    if ($timedOut -and -not $reason) { $reason = 'killed after the script timeout' }
    $script:lastStderr = $errText
    if ($reason -and $errText) { $reason = $reason + ' [stderr: ' + $errText + ']' }
    if ($isWarmup) { $reason = $null }
    $rel = 'runs/' + [System.IO.Path]::GetFileName($outFile)
    Add-Manifest ([ordered]@{
        file = $rel; toolkit = $tk; variant = 'default'; scenario = $name; index = $index; attempt = $attempt
        warmup = [bool]$isWarmup; phase = $phase; exit_code = $exit; wall_s = [math]::Round($wall, 2)
        launch_epoch_ms = $epoch; frontmost_ok = $fgResult; discarded = $reason
        mem_tool = 'Get-Process'; mem = $mem; stderr = $errText
    })
    $script:didRun[$tk] = $script:didRun[$tk] + 1
    return $reason
}

function Invoke-Slot($tk, $name, $bench, $extra, $snapKey, $samples, $checkFg, $index, $phase) {
    $maxAttempts = if ($q -or $Cold) { 1 } else { 3 }
    for ($att = 1; $att -le $maxAttempts; $att++) {
        $reason = Invoke-Probe $tk $name $bench $extra $snapKey $samples $checkFg $index $att $false $phase
        if (-not $reason) {
            Write-Host ('  ok       ' + $tk + ' ' + $name + ' #' + $index + ' (attempt ' + $att + ')')
            Start-Sleep -Seconds $pause
            return
        }
        Write-Host ('  DISCARD  ' + $tk + ' ' + $name + ' #' + $index + ' attempt ' + $att + ': ' + $reason) -ForegroundColor Yellow
        Start-Sleep -Seconds $pause
    }
    Write-Host ('  GAVE UP  ' + $tk + ' ' + $name + ' #' + $index + ' after ' + $maxAttempts + ' attempt(s)') -ForegroundColor Red
}

# ---------------------------------------------------------------------------------------------
# 6. Preflight: can each probe open a window and write a result here?
# ---------------------------------------------------------------------------------------------
$usable = @{ gpui = $true; slint = $true }
if (-not $Cold) {
    Write-Host ''
    Write-Host 'Preflight: one start-up of each probe (also the warm-up launch)'
    foreach ($tk in @('gpui', 'slint')) {
        $r = Invoke-Probe $tk 'startup' 'startup' @() 'date' @() $false 0 1 $true 'warmup'
        $f = Join-Path $runsDir ($tk + '-warmup.json')
        $ok = (Test-Path $f) -and (-not ([System.IO.File]::ReadAllText($f) -match '"error"\s*:'))
        if (-not $ok) {
            $usable[$tk] = $false
            $why = 'no result file written'
            if ($script:lastStderr) { $why = $why + ' (stderr: ' + $script:lastStderr + ')' }
            if (Test-Path $f) { $why = ([regex]::Match([System.IO.File]::ReadAllText($f), '"error"\s*:\s*"([^"]*)"')).Groups[1].Value }
            Write-Host ('  ' + $tk + ' CANNOT RUN here: ' + $why) -ForegroundColor Red
            Write-Host '    (no usable display or graphics driver? a hosted CI runner? a VM without 3D acceleration?)' -ForegroundColor Red
        } else {
            Write-Host ('  ' + $tk + ' ok')
        }
    }
    Start-Sleep -Seconds $pause
}

# ---------------------------------------------------------------------------------------------
# 7. The alternating run plan.
# ---------------------------------------------------------------------------------------------
$phaseName = if ($Cold) { 'cold' } else { 'main' }
$order = @('gpui', 'slint')
if ($First -eq 'slint') { $order = @('slint', 'gpui') }
$anyUsable = $usable['gpui'] -or $usable['slint']
$runError = $null
try {
if (-not $anyUsable) {
    Write-Host ''
    Write-Host 'Neither probe could open a window on this machine. No measurements were taken.' -ForegroundColor Red
} else {
    foreach ($s in $plan) {
        $name = $s[0]; $bench = $s[1]; $extra = $s[2]; $reps = $s[3]; $snapKey = $s[5]; $samples = $s[6]; $checkFg = $s[7]
        Write-Host ''
        Write-Host ('== ' + $name + ' x ' + $reps + ' per toolkit')
        for ($i = 1; $i -le $reps; $i++) {
            $o = $order
            if (($i % 2) -eq 0) { $o = @($order[1], $order[0]) }
            foreach ($tk in $o) {
                if (-not $usable[$tk]) { continue }
                Invoke-Slot $tk $name $bench $extra $snapKey $samples $checkFg $i $phaseName
            }
        }
    }
}
} catch {
    $runError = [string]$_.Exception.Message
    Write-Host ('ERROR during the run plan: ' + $runError) -ForegroundColor Red
    Write-Host 'The results so far are kept and will be zipped.' -ForegroundColor Red
}
$loadEnd = Get-CpuLoad

# ---------------------------------------------------------------------------------------------
# 8. Git cost (needs Git for Windows).
# ---------------------------------------------------------------------------------------------
$gitStatus = 'skipped'
if ($Cold) {
    $gitStatus = 'not part of a cold-start run'
} elseif ($SkipGit) {
    $gitStatus = 'skipped by -SkipGit'
} elseif (-not $gitCmd) {
    $gitStatus = 'Git for Windows is NOT installed: git-cost was not run. Install it from https://git-scm.com/download/win and run the script again.'
    Write-Host ''
    Write-Host $gitStatus -ForegroundColor Yellow
} else {
    Write-Host ''
    Write-Host '== Git cost: generating the 100,000-commit repository on the local disk, then git-cost'
    $work = Join-Path $env:TEMP 'gitmedussa-probe-repo-100k'
    try {
        $wroot = [System.IO.Path]::GetPathRoot($work)
        $wdi = New-Object System.IO.DriveInfo($wroot)
        if ($wdi.DriveType -eq [System.IO.DriveType]::Network) { throw 'TEMP is on a network drive' }
        if (Test-Path $work) { Remove-Item -Recurse -Force $work }
        $fix = Join-Path $here 'probe-fixture.exe'
        $cost = Join-Path $here 'git-cost.exe'
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $pr = Start-Process -FilePath $fix -ArgumentList @('gen-repo', ('"' + $work + '"')) -NoNewWindow -Wait -PassThru -RedirectStandardOutput (Join-Path $resDir 'gen-repo.out.txt') -RedirectStandardError (Join-Path $resDir 'gen-repo.err.txt')
        Write-Host ('  gen-repo exit ' + $pr.ExitCode + ' after ' + [math]::Round($sw.Elapsed.TotalSeconds) + ' s')
        if ($pr.ExitCode -ne 0) { throw 'probe-fixture gen-repo failed' }
        $costOut = Join-Path $resDir 'git-cost.json'
        $costArgs = @(('"' + $work + '"'), '--out', ('"' + $costOut + '"'))
        if ($q) { $costArgs += @('--iterations', '20') }
        $sw.Restart()
        $pc = Start-Process -FilePath $cost -ArgumentList $costArgs -NoNewWindow -Wait -PassThru -RedirectStandardOutput (Join-Path $resDir 'git-cost.out.txt') -RedirectStandardError (Join-Path $resDir 'git-cost.err.txt')
        Write-Host ('  git-cost exit ' + $pc.ExitCode + ' after ' + [math]::Round($sw.Elapsed.TotalSeconds) + ' s')
        if ($pc.ExitCode -ne 0) { throw 'git-cost failed' }
        $gitStatus = 'ok'
    } catch {
        $gitStatus = 'failed: ' + $_.Exception.Message
        Write-Host ('  ' + $gitStatus) -ForegroundColor Red
    }
    try { if (Test-Path $work) { Remove-Item -Recurse -Force $work } } catch { }
}

# ---------------------------------------------------------------------------------------------
# 9. Wrap up.
# ---------------------------------------------------------------------------------------------
$machine['cpu_load_percent_end'] = $loadEnd
$machine['git_cost'] = $gitStatus
$machine['probes_usable'] = @{ gpui = $usable['gpui']; slint = $usable['slint'] }
$machine['run_error'] = $runError
try { [System.IO.File]::WriteAllText($machineFile, (ConvertTo-Json -InputObject $machine -Depth 6), $utf8) } catch { Write-Host ('cannot rewrite machine.json: ' + $_.Exception.Message) -ForegroundColor Red }

$zip = Join-Path $here ($resName + '.zip')
try {
    if (Test-Path $zip) { Remove-Item -Force $zip }
    Compress-Archive -Path $resDir -DestinationPath $zip -Force
} catch {
    Write-Host ('cannot create the zip: ' + $_.Exception.Message + ' - zip the folder ' + $resDir + ' by hand') -ForegroundColor Red
}

Write-Host ''
Write-Host '--------------------------------------------------------------------------'
if (-not $anyUsable) {
    Write-Host 'No probe could run here. The result folder only records that.' -ForegroundColor Red
}
Write-Host ('Results folder : ' + $resDir)
Write-Host ('BRING BACK THIS ZIP: ' + $zip) -ForegroundColor Green
Write-Host 'On the Mac, unzip it into spikes/measure/results/ and run:'
Write-Host ('  python3 spikes/measure/analyze.py spikes/measure/results/' + $resName)
Write-Host '--------------------------------------------------------------------------'
exit 0
