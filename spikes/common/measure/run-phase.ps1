<#
.SYNOPSIS
  Runs one phase of the S-A measurement plan, one process at a time, resumable (finished runs are skipped).

  matrix : {skia, femtovg-wgpu} x {compare off,on} x {blur off,on}, 1920x1080, 120 s window, 3 runs, interleaved
  drag   : compare on, blur on, scripted 60 Hz split drag, 120 s window, 3 runs per renderer
  mem    : empty window (--empty), the spike at 960x540, per renderer, 3 runs of a 60 s window (private-bytes breakdown)
  soak   : compare on, blur on, 600 s window, 1 run per renderer
  upload : compare on, blur on, --upload staging, 3 runs per renderer (+ 1 drag run each), 120 s window
  soak-staging : like soak with --upload staging
#>
param(
    [Parameter(Mandatory)] [ValidateSet("matrix", "drag", "mem", "soak", "upload", "soak-staging")] [string] $Phase,
    # Rerun exactly one run of the phase, e.g. -Phase matrix -Only skia-con-bon -Run 3 (tag skia-con-bon-run3).
    # Without -Run the tag must equal -Only (single-run configs such as skia-soak). An existing run with that tag is moved to
    # results\discarded\ first (use only for a truncated run).
    [string] $Only = "",
    [int] $Run = 0
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$results = [System.IO.Path]::GetFullPath("$here\..\..\results")
$renderers = @("skia", "femtovg-wgpu")
$progress = "$results\progress.log"

function Go($tag, $dir, $splat) {
    if ($Only -ne "") {
        $want = if ($Run -gt 0) { "$Only-run$Run" } else { $Only }
        if ($tag -ne $want) { return }
        $old = Get-ChildItem $dir -Filter "$tag-*" -ErrorAction SilentlyContinue
        if ($old) {
            New-Item -ItemType Directory -Force "$results\discarded" | Out-Null
            $old | ForEach-Object { Move-Item $_.FullName "$results\discarded\$($_.Name)" -Force }
        }
    }
    $frames = "$dir\$tag-frames.csv"
    $done = "$dir\$tag-sampler.csv.summary.txt"
    if ((Test-Path $frames) -and (Test-Path $done)) { Write-Host "[$tag] already done"; return }
    $t = Get-Date -Format "HH:mm:ss"
    "$t start $tag" | Add-Content $progress
    & "$here\run-one.ps1" -Tag $tag -OutDir $dir -VmStats @splat
    "$((Get-Date -Format 'HH:mm:ss')) done  $tag" | Add-Content $progress
}

switch ($Phase) {
    "matrix" {
        foreach ($n in 1..3) {
            foreach ($cmp in "off", "on") {
                foreach ($blur in "off", "on") {
                    foreach ($r in $renderers) {
                        Go "$r-c$cmp-b$blur-run$n" "$results\matrix" @{ Renderer = $r; Compare = $cmp; Blur = $blur }
                    }
                }
            }
        }
    }
    "drag" {
        foreach ($n in 1..3) {
            foreach ($r in $renderers) {
                Go "$r-con-bon-drag-run$n" "$results\drag" @{ Renderer = $r; Compare = "on"; Blur = "on"; Drag = $true }
            }
        }
    }
    "mem" {
        foreach ($n in 1..3) {
            foreach ($r in $renderers) {
                Go "$r-empty-run$n" "$results\mem" @{ Renderer = $r; Empty = $true; Window = 60 }
                Go "$r-960x540-con-bon-run$n" "$results\mem" @{ Renderer = $r; Size = "960x540"; Compare = "on"; Blur = "on"; Window = 60 }
            }
        }
        Go "skia-empty-nowgpu-run1" "$results\mem" @{ Renderer = "skia"; Empty = $true; NoWgpu = $true; Window = 60 }
    }
    "soak" {
        foreach ($r in $renderers) {
            Go "$r-soak" "$results\soak" @{ Renderer = $r; Compare = "on"; Blur = "on"; Window = 600 }
        }
    }
    "upload" {
        foreach ($n in 1..3) {
            foreach ($r in $renderers) {
                Go "$r-con-bon-staging-run$n" "$results\upload-fix" @{ Renderer = $r; Compare = "on"; Blur = "on"; Upload = "staging" }
            }
        }
        foreach ($r in $renderers) {
            Go "$r-con-bon-staging-drag-run1" "$results\upload-fix" @{ Renderer = $r; Compare = "on"; Blur = "on"; Upload = "staging"; Drag = $true }
        }
    }
    "soak-staging" {
        foreach ($r in $renderers) {
            Go "$r-soak-staging" "$results\upload-fix" @{ Renderer = $r; Compare = "on"; Blur = "on"; Upload = "staging"; Window = 600 }
        }
    }
}
Write-Host "phase $Phase finished"
