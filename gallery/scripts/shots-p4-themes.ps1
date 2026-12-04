# Phase 4 WP1: the final themes. Pictures of every Phase 3 page state (the rows of check-phase3.ps1, section 8.3 of
# phase-3-widgets.md) and of the two Phase 4 stub pages, in both themes, through the control channel, plus the objective
# checks of phase-4-themes-editor.md 10.3:
#   - `pixel` on the page background of the dark main window and, after `theme liquid-light`, of the light one: recorded,
#     and it must match `bg` over the Mica fallback within +-3 LSB (F20; MICA_DARK / MICA_LIGHT in nuk::theme::contrast);
#   - `profile` across the left edge of the Segmented track and of a Card, in the light and the dark theme: the light
#     lite hairline is a step of >= 12 LSB just outside the edge, the dark one has none (<= 3 LSB).
# Quiet, `--compare --size 880,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-4-shots/<page>-<state>.png and <page>-<state>-compare.png
# (docs/design/phase-4-shots/before/ holds the Phase 3 pictures of commit 3017019, for the before/after comparison.)
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-p4-themes.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the objective checks hold, "0 check(s) failed",
# and run-watched.ps1 exits 0 (no foreground, window or cursor-clip change). run-watched.ps1 builds the test-control gallery.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }
$Shots4 = if ($env:NUK_SHOTS_DIR) { $env:NUK_SHOTS_DIR } else { Join-Path $Root "docs\design\phase-4-shots" }   # NUK_SHOTS_DIR: another folder (WP1b: ...\phase-4-shots\font)
New-Item -ItemType Directory -Force $Shots4 | Out-Null
$started = Get-Date

# page, state, wait after the state change (ms): longer than motion.slow (300) for the popups, which open from a timer
$steps = @()
function Add-Step([string]$page, [string[]]$states) { foreach ($s in $states) { $script:steps += , @($page, $s, $(if ($s -eq "default" -or $s -eq "calm") { 500 } else { 900 })) } }
Add-Step "themes" @("default"); Add-Step "tokens" @("default"); Add-Step "shell" @("default")
Add-Step "glass" @("default", "measure", "perf-regular-6", "perf-lite-20")
Add-Step "icon" @("default"); Add-Step "button" @("default")
Add-Step "switch" @("default", "disabled"); Add-Step "toggle-row" @("default", "disabled"); Add-Step "slider" @("default", "disabled")
Add-Step "meter" @("default", "peaks", "progress"); Add-Step "text-field" @("default", "disabled"); Add-Step "segmented" @("default", "disabled")
Add-Step "select" @("default", "open", "open-long", "empty")
Add-Step "popover" @("default", "open-start", "open-end", "open-flip")
Add-Step "menu" @("default", "open")
Add-Step "toast" @("default", "toast", "toast-undo", "toast-long")
Add-Step "card" @("default"); Add-Step "banner" @("default")
Add-Step "dialog" @("default", "open", "open-busy")
Add-Step "title-bar" @("default", "settings-open")
Add-Step "tabs" @("default", "second")
Add-Step "drawer" @("default", "docked", "overlay")
Add-Step "reorder-list" @("default", "lifted", "dragging")
Add-Step "color-field" @("default"); Add-Step "theme-editor" @("default")      # the Phase 4 stubs open
Add-Step "typical" @("calm", "default", "select", "menu", "dialog", "devices", "settings")
Add-Step "button" @("tooltip")      # last: the bubble stays up after a page change, so it must not sit over the other pictures

if ($env:NUK_SHOTS_ONLY) { $steps = @($steps | Where-Object { $_[0] -match $env:NUK_SHOTS_ONLY }) }   # a quick run: only the pages matching this regex

function Hex([double[]]$c) { return ("#{0:x2}{1:x2}{2:x2}" -f [int]$c[0], [int]$c[1], [int]$c[2]) }
# `bg` of a built-in theme file over the Mica fallback (F20): per channel, rounded
function Expected-Page([string]$themeFile, [int]$mica) {
    $bg = (Get-Content (Join-Path $Root "crates\nuk\themes\$themeFile") -Raw | ConvertFrom-Json).kit."window-background"
    $r = [Convert]::ToInt32($bg.Substring(1, 2), 16); $g = [Convert]::ToInt32($bg.Substring(3, 2), 16); $b = [Convert]::ToInt32($bg.Substring(5, 2), 16); $a = [Convert]::ToInt32($bg.Substring(7, 2), 16)
    return @(@($r, $g, $b) | ForEach-Object { [math]::Round(($_ * $a + $mica * (255 - $a)) / 255, [MidpointRounding]::AwayFromZero) })
}

$log = Join-Path $Scratch "shots-p4-themes.log"
$winSize = if ($env:NUK_SHOTS_SIZE) { $env:NUK_SHOTS_SIZE } else { "880,700" }   # NUK_SHOTS_SIZE: a taller window to see a whole page (WP1b review)
$p = Start-Gallery @("--compare", "--page", "themes", "--size", $winSize) $log @{ NUK_GALLERY_QUIT_MS = 240000 }
try {
    $h = Wait-MainWindow $p
    Check "main window opens" ($h -ne [IntPtr]::Zero)
    $two = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 8000 -and -not $two) {
        $r = Send-Control $p "ping"
        if (@($r.result.windows).Count -eq 2) { $two = $r.result } else { Start-Sleep -Milliseconds 100 }
    }
    Check "two windows (dark main, light compare)" ($null -ne $two) "scale=$($two.scale)"
    $scale = [double]$two.scale
    if ($scale -le 0) { $scale = 1.0 }
    Start-Sleep -Milliseconds 800

    # ---- 1. pictures ---------------------------------------------------------------------------------------------------
    foreach ($s in $steps) {
        $page, $state, $wait = $s
        if ($state -ne "default" -and $state -ne "calm") {      # a state that opens something starts from the closed page
            $null = Send-Control $p "demo $page default"
            Start-Sleep -Milliseconds 400
        }
        $r = Send-Control $p "demo $page $state"
        Check "demo $page $state" ($r -and $r.ok -and $r.result.state -eq $state)
        Start-Sleep -Milliseconds $wait
        $name = "$page-$state.png"
        $r = Send-Control $p "shot $(Join-Path $Shots4 $name)" 30000
        Check "shot $name" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
        foreach ($f in @($r.result.files)) {
            $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
            Check "picture $(Split-Path -Leaf $f.path) > 10 KB, written by this run" ($len -gt 10240 -and (Get-Item $f.path).LastWriteTime -ge $started) "$len bytes"
        }
    }

    # ---- 2. the page background (F20) ----------------------------------------------------------------------------------
    "==== page pixel: bg over the Mica fallback (+-3 LSB) ===="
    # The bottom-left margin of the gallery page (`geom gallery-page`: the page's own box, wherever the layout puts it): every page keeps
    # a margin there, so nothing is drawn and the pixel is the page.
    $null = Send-Control $p "demo tokens default"
    $null = Send-Control $p "theme liquid-dark"
    Start-Sleep -Milliseconds 700
    $gp = (Send-Control $p "geom gallery-page").result
    $px = [int][math]::Round($gp.x + 6 * $scale); $py = [int][math]::Round($gp.y + $gp.h - 6 * $scale)
    $r = Send-Control $p "pixel $px $py"
    $dark = @($r.result.r, $r.result.g, $r.result.b)
    $want = Expected-Page "liquid-dark.json" 0x20
    $dd = ($dark | ForEach-Object -Begin { $i = 0 } -Process { [math]::Abs($_ - $want[$i]); $i++ } | Measure-Object -Maximum).Maximum
    Check "dark page pixel $(Hex $dark) vs bg over #202020 = $(Hex $want)" ($r -and $r.ok -and $dd -le 3) "max channel difference $dd (alpha $($r.result.a))"
    $null = Send-Control $p "theme liquid-light"
    Start-Sleep -Milliseconds 900
    $r = Send-Control $p "pixel $px $py"
    $light = @($r.result.r, $r.result.g, $r.result.b)
    $want = Expected-Page "liquid-light.json" 0xf3
    $dl = ($light | ForEach-Object -Begin { $i = 0 } -Process { [math]::Abs($_ - $want[$i]); $i++ } | Measure-Object -Maximum).Maximum
    Check "light page pixel $(Hex $light) vs bg over #f3f3f3 = $(Hex $want)" ($r -and $r.ok -and $dl -le 3) "max channel difference $dl (alpha $($r.result.a))"

    # ---- 3. the lite hairline: a step just outside the left edge ----------------------------------------------------------
    "==== lite hairline: profile across the left edge (outer ring vs 4 px further out) ===="
    # 17 samples, one per physical pixel, from 8 px outside the edge to 8 px inside; the ring is the 1 px (logical) line just
    # outside the edge. Step = the largest channel difference between a sample of the ring (1 or 2 px out) and the page 4 px out.
    function Edge-Step([string]$geom, [string]$theme) {
        $null = Send-Control $p "theme $theme"
        Start-Sleep -Milliseconds 900
        $g = Send-Control $p "geom $geom"
        if (-not $g -or -not $g.ok) { return $null }
        $x = [int][math]::Round($g.result.x); $y = [int][math]::Round($g.result.y + $g.result.h / 2)
        $r = Send-Control $p "profile $($x - 8) $y $($x + 8) $y 17" 30000
        if (-not $r -or -not $r.ok) { return $null }
        $s = @($r.result.samples)                  # s[8] is the edge pixel, s[7] the first outside
        $best = 0.0; $row = @()
        foreach ($k in 1, 2) {
            $d = (0..2 | ForEach-Object { [math]::Abs($s[8 - $k][$_] - $s[4][$_]) } | Measure-Object -Maximum).Maximum
            if ($d -gt $best) { $best = $d }
        }
        $row = $s | ForEach-Object { Hex $_ }
        return @{ step = $best; row = ($row -join " ") }
    }
    $null = Send-Control $p "demo segmented default"
    Start-Sleep -Milliseconds 600
    foreach ($case in @(@("segmented-track", "segmented"), @("card-output", "card"))) {
        $geom, $page = $case
        $null = Send-Control $p "demo $page default"
        Start-Sleep -Milliseconds 700
        $l = Edge-Step $geom "liquid-light"
        Check "light $geom : the lite hairline is a step >= 12 LSB" ($null -ne $l -and $l.step -ge 12) "step $($l.step); samples out>in: $($l.row)"
        $d = Edge-Step $geom "liquid-dark"
        Check "dark $geom : no hairline step (<= 3 LSB)" ($null -ne $d -and $d.step -le 3) "step $($d.step); samples out>in: $($d.row)"
    }
    $null = Send-Control $p "theme liquid-dark"
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
