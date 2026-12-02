<#
.SYNOPSIS
  One S-D measurement: launches slint-glass, samples it for one 30 s window after a 5 s warm-up, keeps the frame CSV, the app log and
  the sampler CSV, and records whether any compile (rustc / cargo / link / cl) overlapped the run (Phase 2 builds share this machine).

.DESCRIPTION
  Files in -OutDir:  <Tag>-frames.csv  <Tag>-sampler.csv  <Tag>-sampler.csv.summary.txt  <Tag>-app.log  <Tag>-meta.txt
  meta.txt has: exe, args, compile processes at start / mid / end (count), scale factor.
  -Scale 1.5 sets SLINT_SCALE_FACTOR for the child process.

.EXAMPLE
  .\run-glass.ps1 -Variant femtovg-wgpu -Tag fv-100-n3-lens-on -OutDir ..\..\results\glass\perf -AppArgs "--scene","video","--count","3","--lens","on","--hero","off"
#>
param(
    [Parameter(Mandatory)] [string] $Variant,
    [Parameter(Mandatory)] [string] $Tag,
    [Parameter(Mandatory)] [string] $OutDir,
    [string[]] $AppArgs = @(),
    [string] $Scale = "",
    [int] $Window = 30,
    [int] $Warmup = 5,
    [hashtable] $Env = @{},
    [switch] $SkipDone
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe = [System.IO.Path]::GetFullPath("$here\..\..\slint-glass\target\$Variant\release\slint-glass.exe")
New-Item -ItemType Directory -Force $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$frames = "$OutDir\$Tag-frames.csv"
$log = "$OutDir\$Tag-app.log"
$errlog = "$OutDir\$Tag-app.err.log"
$sampler = "$OutDir\$Tag-sampler.csv"
$meta = "$OutDir\$Tag-meta.txt"
if ($SkipDone -and (Test-Path $meta)) { Write-Host "[$Tag] already complete, skipped"; return }

function CompileProcs { @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^(rustc|cargo|link|cl|lld-link|cc1plus)$' } | ForEach-Object { $_.ProcessName }) }

$appSeconds = $Window + $Warmup + 12
$argList = @($AppArgs) + @("--seconds", $appSeconds, "--warmup", ($Warmup + 3), "--out", $frames)
$envSet = @{}
if ($Scale) { $envSet["SLINT_SCALE_FACTOR"] = $Scale }
foreach ($k in $Env.Keys) { $envSet[$k] = $Env[$k] }
$old = @{}
foreach ($k in $envSet.Keys) { $old[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $envSet[$k]) }
$c0 = CompileProcs
Write-Host "[$Tag] launching: $exe $($argList -join ' ')  (compile procs at start: $($c0.Count))"
# the window is created inactive and off screen by the app (--no-activate / --position defaults); never given focus
$p = Start-Process -FilePath $exe -ArgumentList $argList -WindowStyle Normal -PassThru -RedirectStandardOutput $log -RedirectStandardError $errlog
foreach ($k in $envSet.Keys) { [Environment]::SetEnvironmentVariable($k, $old[$k]) }
Start-Sleep -Seconds 4
if ($p.HasExited) { throw "[$Tag] app exited early with code $($p.ExitCode); see $log / $errlog" }
& "$here\run-sampler.ps1" -ProcessNames slint-glass -Seconds ($Window + $Warmup) -WarmupSeconds $Warmup -Out $sampler | Out-Null
$c1 = CompileProcs
if (-not $p.WaitForExit(($appSeconds + 30) * 1000)) {
    Write-Host "[$Tag] app did not exit in time, killing"
    $p.Kill()
}
$c2 = CompileProcs
$all = @($c0) + @($c1) + @($c2)
@(
    "exe=$exe"
    "args=$($argList -join ' ')"
    "scale=$Scale"
    "env=$(($envSet.GetEnumerator() | ForEach-Object { $_.Key + '=' + $_.Value }) -join ';')"
    "compile_start=$($c0.Count)"
    "compile_mid=$($c1.Count)"
    "compile_end=$($c2.Count)"
    "compile_overlap=$(if ($all.Count -gt 0) { 'yes' } else { 'no' })"
    "exit=$($p.ExitCode)"
) | Set-Content -Encoding ascii $meta
Write-Host "[$Tag] done, exit $($p.ExitCode), compile overlap: $(if ($all.Count -gt 0) { 'YES' } else { 'no' })"
Start-Sleep -Seconds 2
