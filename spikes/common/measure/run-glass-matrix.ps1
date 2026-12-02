<#
.SYNOPSIS
  The S-D measurement matrix (one 30 s window after a 5 s warm-up per run, run-glass.ps1): scaling rows, idle / S-B-like rows, fallback rows.

.PARAMETER Set
  scaling100 | scaling150 | idle | fallback | all

.EXAMPLE
  .\run-glass-matrix.ps1 -Set scaling100 -Variants femtovg-wgpu,skia -OutDir ..\..\results\glass\perf
#>
param(
    [ValidateSet("scaling100", "scaling150", "idle", "fallback", "all")] [string] $Set = "all",
    [string[]] $Variants = @("femtovg-wgpu", "skia"),
    [string] $OutDir = "..\..\results\glass\perf"
)
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$run = "$here\run-glass.ps1"
$short = @{ "femtovg-wgpu" = "fv"; "skia" = "sk"; "femtovg-nolens" = "fvnl"; "femtovg-panel" = "fvp"; "femtovg-panel-noglass" = "fvpn"; "software" = "sw" }

if ($Set -in "scaling100", "all") {
    foreach ($v in $Variants) {
        foreach ($n in 0, 1, 3, 6, 12) {
            foreach ($l in "off", "on") {
                & $run -SkipDone -Variant $v -Tag "$($short[$v])-s100-n$n-lens$l" -OutDir $OutDir -AppArgs "--scene", "video", "--size", "1920x1080", "--count", $n, "--lens", $l, "--hero", "off", "--theme", "liquid-dark"
            }
        }
    }
}
if ($Set -in "scaling150", "all") {
    foreach ($v in $Variants) {
        foreach ($n in 0, 3, 12) {
            foreach ($l in "off", "on") {
                & $run -SkipDone -Variant $v -Tag "$($short[$v])-s150-n$n-lens$l" -OutDir $OutDir -Scale "1.5" -AppArgs "--scene", "video", "--size", "2520x1440", "--window", "2560x1440", "--count", $n, "--lens", $l, "--hero", "off", "--theme", "liquid-dark"
            }
        }
    }
}
if ($Set -in "idle", "all") {
    foreach ($v in "femtovg-wgpu", "skia", "femtovg-panel", "femtovg-panel-noglass") {
        foreach ($m in "off", "on") {
            & $run -SkipDone -Variant $v -Tag "$($short[$v])-panel-meters$m" -OutDir $OutDir -AppArgs "--scene", "panel", "--meters", $m, "--place", "stripes", "--theme", "liquid-dark"
        }
    }
}
if ($Set -in "fallback", "all") {
    foreach ($n in 0, 3) {
        & $run -SkipDone -Variant femtovg-nolens -Tag "fvnl-s100-n$n-lenson" -OutDir $OutDir -AppArgs "--scene", "video", "--size", "1920x1080", "--count", $n, "--lens", "on", "--hero", "off", "--theme", "liquid-dark"
    }
}
