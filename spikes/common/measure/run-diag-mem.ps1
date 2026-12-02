param([string] $Only = "")
# Targeted runs for the +240 MB private-bytes mode (results\mem-diag): --trace (100 ms memory lines, winit events), 30 s windows.
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$out = [System.IO.Path]::GetFullPath("$here\..\..\results\mem-diag")
$progress = [System.IO.Path]::GetFullPath("$here\..\..\results\progress.log")
function Go($tag, $extra, $splat) {
    if ($Only -ne "" -and $tag -notlike "*$Only*") { return }
    if (Test-Path "$out\$tag-sampler.csv.summary.txt") { return }
    "$((Get-Date -Format 'HH:mm:ss')) start $tag" | Add-Content $progress
    & "$here\run-one.ps1" -Tag $tag -OutDir $out -VmStats -Window 30 -Warmup 5 -Extra $extra @splat
    "$((Get-Date -Format 'HH:mm:ss')) done  $tag" | Add-Content $progress
}
foreach ($n in 1..3) {
    Go "skia-con-bon-drag-trace-run$n" @("--trace") @{ Renderer = "skia"; Drag = $true }
    Go "skia-con-bon-nodrag-trace-run$n" @("--trace") @{ Renderer = "skia" }
    Go "skia-con-bon-drag-poll-trace-run$n" @("--trace", "--poll") @{ Renderer = "skia"; Drag = $true }
    Go "femtovg-wgpu-960x540-trace-run$n" @("--trace") @{ Renderer = "femtovg-wgpu"; Size = "960x540" }
}
