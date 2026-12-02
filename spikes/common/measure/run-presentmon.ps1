<#
.SYNOPSIS
  Captures a process with PresentMon 2.x (Intel) to CSV (DESIGN.md 6.0).

.DESCRIPTION
  PresentMon needs an ETW session: run this from an ELEVATED PowerShell, or as a member of the "Performance Log Users"
  group. Without either, the script says so and exits with code 3; then rely on the in-app `t_after_render` intervals in the
  frame CSV (summary printed by the spike at exit).
  PresentMon is not in the repo. If bin\PresentMon-*.exe is missing, the script downloads the signed x64 console build from
  https://github.com/GameTechDev/PresentMon/releases (v2.6.0) into bin\ (gitignored).
  Columns to read: MsBetweenPresents and MsBetweenDisplayChange (use --v1_metrics for the 1.x names). Content frames only:
  filter on the target process; dropped frames have no display change.

.EXAMPLE
  # elevated shell, spike already running:
  .\run-presentmon.ps1 -ProcessName slint-preview.exe -Seconds 120 -Out ..\..\results\slint-skia-presentmon.csv
#>
param(
    [Parameter(Mandatory)] [string] $ProcessName,
    [int] $Seconds = 120,
    [string] $Out = "presentmon.csv",
    [int] $DelaySeconds = 0
)
$ErrorActionPreference = "Stop"
$bin = Join-Path $PSScriptRoot "bin"
$version = "2.6.0"
$exe = Get-ChildItem $bin -Filter "PresentMon-*.exe" -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1
if (-not $exe) {
    New-Item -ItemType Directory -Force $bin | Out-Null
    $url = "https://github.com/GameTechDev/PresentMon/releases/download/v$version/PresentMon-$version-x64.exe"
    Write-Host "downloading $url"
    Invoke-WebRequest $url -OutFile (Join-Path $bin "PresentMon-$version-x64.exe")
    $exe = Get-Item (Join-Path $bin "PresentMon-$version-x64.exe")
}

$id = [Security.Principal.WindowsIdentity]::GetCurrent()
$elevated = (New-Object Security.Principal.WindowsPrincipal $id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$inGroup = $id.Groups | Where-Object { try { $_.Translate([Security.Principal.NTAccount]).Value -like '*\Performance Log Users' } catch { $false } }
if (-not $elevated -and -not $inGroup) {
    Write-Host "PresentMon cannot run here: this shell is not elevated and the user is not in 'Performance Log Users'."
    Write-Host "Run from an elevated PowerShell, or use the in-app t_after_render intervals (spike frame CSV) instead."
    exit 3
}

$dir = Split-Path -Parent ([System.IO.Path]::GetFullPath($Out))
if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
& $exe.FullName --process_name $ProcessName --output_file $Out --timed $Seconds --delay $DelaySeconds --terminate_after_timed --no_console_stats --stop_existing_session
if ($LASTEXITCODE -ne 0) { Write-Host "PresentMon exited with $LASTEXITCODE"; exit $LASTEXITCODE }

$rows = Import-Csv $Out
$col = if ($rows[0].PSObject.Properties.Name -contains 'MsBetweenPresents') { 'MsBetweenPresents' } else { 'msBetweenPresents' }
$v = @($rows | ForEach-Object { [double]$_.$col } | Sort-Object)
function Pct($p) { $v[[int][math]::Round(($v.Count - 1) * $p)] }
Write-Host ("{0} frames; {1}: median {2:N2}  p95 {3:N2}  p99 {4:N2}  max {5:N2} ms" -f $v.Count, $col, (Pct 0.5), (Pct 0.95), (Pct 0.99), $v[-1])
