<#
.SYNOPSIS
  Opens one probe for the hands-on check in CHECKLIST.md.

.DESCRIPTION
  Usage:  powershell -ExecutionPolicy Bypass -File .\run-windows.ps1 gpui
          powershell -ExecutionPolicy Bypass -File .\run-windows.ps1 slint
          add -Topo to open the topological-order snapshot instead of the date-order one.

  Run it from the folder that holds probe-gpui.exe, probe-slint.exe, the two .snap files and
  probe-20k.diff. The probe opens as a normal interactive window; close the window to end it.
#>
param(
    [Parameter(Mandatory = $true, Position = 0)][ValidateSet('gpui', 'slint')][string]$Toolkit,
    [switch]$Topo
)
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$snap = Join-Path $here ($(if ($Topo) { 'probe-100k-topo.snap' } else { 'probe-100k-date.snap' }))
$diff = Join-Path $here 'probe-20k.diff'
$exe = Join-Path $here ('probe-' + $Toolkit + '.exe')
foreach ($f in @($exe, $snap, $diff)) {
    if (-not (Test-Path $f)) { Write-Host ('Missing: ' + $f) -ForegroundColor Red; exit 1 }
}
Write-Host ('Starting ' + $exe)
Write-Host 'Close the probe window when you are done.'
$p = Start-Process -FilePath $exe -ArgumentList @('--snapshot', ('"' + $snap + '"'), '--diff', ('"' + $diff + '"')) -PassThru
$p.WaitForExit()
