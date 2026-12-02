<#
.SYNOPSIS
  One S-A measurement: launches slint-preview, runs run-sampler.ps1 against it, keeps the in-app frame CSV, the app log and the sampler CSV.

.DESCRIPTION
  Timeline: app starts with --seconds (Window + Warmup + 15); the sampler starts ~3.5 s after launch, runs Window + Warmup
  seconds (first sample dropped by the sampler) and reports from Warmup on. The in-app CSV is cut by analyze.py to the same
  Warmup..Warmup+Window span, counted from the first rendered frame.

  Files written to -OutDir:  <Tag>-frames.csv  <Tag>-sampler.csv  <Tag>-sampler.csv.summary.txt  <Tag>-app.log

.EXAMPLE
  .\run-one.ps1 -Renderer skia -Compare on -Blur on -Tag skia-con-bon-run1 -OutDir ..\..\results\matrix
#>
param(
    [Parameter(Mandatory)] [ValidateSet("skia", "femtovg-wgpu")] [string] $Renderer,
    [string] $Compare = "on",
    [string] $Blur = "on",
    [string] $Size = "1920x1080",
    [switch] $Drag,
    [switch] $Empty,
    [switch] $NoWgpu,
    [string] $Upload = "write",
    [string] $Backend = "dx12",
    [switch] $VmStats,
    # extra app flags, e.g. -Extra "--trace","--poll"
    [string[]] $Extra = @(),
    [int] $Window = 120,
    [int] $Warmup = 10,
    [Parameter(Mandatory)] [string] $Tag,
    [Parameter(Mandatory)] [string] $OutDir
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe = [System.IO.Path]::GetFullPath("$here\..\..\slint-preview\target\$Renderer\release\slint-preview.exe")
New-Item -ItemType Directory -Force $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$frames = "$OutDir\$Tag-frames.csv"
$log = "$OutDir\$Tag-app.log"
$errlog = "$OutDir\$Tag-app.err.log"
$sampler = "$OutDir\$Tag-sampler.csv"

$appSeconds = $Window + $Warmup + 15
$argList = @("--compare", $Compare, "--blur", $Blur, "--size", $Size, "--seconds", $appSeconds, "--warmup", $Warmup, "--backend", $Backend,
    "--upload", $Upload, "--out", $frames, "--renderer", $Renderer)
if ($Drag) { $argList += "--drag-split" }
if ($Empty) { $argList += "--empty" }
if ($NoWgpu) { $argList += "--no-wgpu" }
if ($VmStats) { $argList += "--vmstats" }
if ($Extra.Count -gt 0) { $argList += $Extra }

Write-Host "[$Tag] launching: $exe $($argList -join ' ')"
$p = Start-Process -FilePath $exe -ArgumentList $argList -PassThru -RedirectStandardOutput $log -RedirectStandardError $errlog
Start-Sleep -Seconds 3.5
if ($p.HasExited) { throw "[$Tag] app exited early with code $($p.ExitCode); see $log / $errlog" }
& "$here\run-sampler.ps1" -ProcessNames slint-preview -Seconds ($Window + $Warmup) -WarmupSeconds $Warmup -Out $sampler | Out-Null
if (-not $p.WaitForExit(($appSeconds + 30) * 1000)) {
    Write-Host "[$Tag] app did not exit in time, killing"
    $p.Kill()
}
Write-Host "[$Tag] app exit code $($p.ExitCode)"
Start-Sleep -Seconds 3
