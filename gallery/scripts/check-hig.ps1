# HIG redesign acceptance (WP7): every package's pictures, the objective picture checks of phase-hig-redesign.md 10.3, and the cost of
# glass on the Typical screen.
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-hig.ps1
# run-watched.ps1 builds the test-control gallery and watches the foreground; this script
#   1. runs every shots-hig-wp*.ps1 of this folder in order (wp1 .. wp5 and wp7; each starts its own gallery process, quiet, `--compare`;
#      wp7 is the Typical screen and Settings pages; wp6, the template, is `templates\scripts\check-template.ps1`),
#   2. the objective picture checks of section 10.3 that still apply after the owner's answers of section 13:
#        (b) scroll edge: on the Settings page the band under the bar is one colour while the page is unscrolled and, scrolled by 40 px,
#            starts at the page colour and falls off to the content over `glass.scroll-edge` (both themes);
#        (d) light hairline: across a light standard button, the pop-up button (Select) and the pull-down button (MenuButton) the edge steps
#            by at least 8 LSB (profile);
#        (e) the gallery bar at 500 and 560 px: the Dark / Light switch and the Compare button lie inside the bar and are not cropped;
#      (a) "no rim on content" and (c) "arrow seam" are dropped: Q3 keeps the glass of cards and buttons in the content layer, and Q8
#      (spike S1) took the popover arrow out;
#   3. the cost of glass on the Typical screen: `perf 300` with `glass full` and with `glass off`, interleaved, 5 rounds, on a release
#      build with the test channel (Build-TestGallery -Release). Pass: p95(full) - p95(off) <= 1.0 ms (R11),
#   4. checks that every page of section 8.3 has a picture of this run in both themes (<page>-<state>.png and its -compare twin, above
#      10 KB), prints "N check(s) failed", and throws when N > 0. Failures are counted the way run-watched.ps1 counts them: every FAIL
#      line, and the closing "N check(s) failed" line of each script.
# NUK_PERF_EXE (optional): a release gallery exe with the test channel for step 3 instead of building one into target\release.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$ScriptsDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$fail = 0
$started = Get-Date
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }
function F([double]$v) { return ("{0:N2}" -f $v) }

# ---- 1. the packages' own picture scripts -------------------------------------------------------------------------------------
$summary = [System.Collections.Generic.List[string]]::new()
function Run-Script([string]$name) {
    "==== $name ===="
    $lines = [System.Collections.Generic.List[string]]::new()
    $threw = $false
    try {
        & (Join-Path $ScriptsDir $name) *>&1 | ForEach-Object { $s = "$_"; $lines.Add($s); $s }
    } catch {
        $threw = $true
        "  ($name threw: $_)"
    }
    # the same count as run-watched.ps1: the FAIL lines, or the closing "N check(s) failed" number when it is larger
    $failed = @($lines | Where-Object { $_ -match "^FAIL " }).Count
    $closing = @($lines | Where-Object { $_ -match "^\d+ check\(s\) failed" }) | Select-Object -Last 1
    if ($closing -match "^(\d+) check\(s\) failed") { $failed = [math]::Max($failed, [int]$Matches[1]) }
    # a script that died before its closing line, or threw with no FAIL line, counts as one failure
    if (-not $closing -or ($threw -and $failed -eq 0)) { $failed = [math]::Max($failed, 1) }
    if ($failed -eq 0) { "PASS $name passes ($(@($lines | Where-Object { $_ -match '^PASS ' }).Count) checks)" } else { $script:fail += $failed; "FAIL $name  $failed failed check(s)" }
}
$shotScripts = @(Get-ChildItem -Path $ScriptsDir -Filter "shots-hig-wp*.ps1" | Sort-Object Name)
# wp6 is the template (templates\scripts\check-template.ps1 takes its pictures): the gallery has no shots-hig-wp6.ps1
$expected = @("shots-hig-wp1.ps1", "shots-hig-wp2.ps1", "shots-hig-wp3.ps1", "shots-hig-wp4.ps1", "shots-hig-wp5.ps1", "shots-hig-wp7.ps1")
$absent = @($expected | Where-Object { $shotScripts.Name -notcontains $_ })
Check "the gallery's picture scripts of WP1 to WP5 and WP7 are all there (WP6 is the template's)" ($absent.Count -eq 0) "found: $(($shotScripts | ForEach-Object { $_.Name }) -join ', '); absent: $($absent -join ', ')"
foreach ($s in $shotScripts) { Run-Script $s.Name }

# ---- 2. the objective picture checks of 10.3 ------------------------------------------------------------------------------------
"==== objective picture checks (10.3) ===="
$log = Join-Path $Scratch "check-hig-objective.log"
# 940 x 420: short enough that the Appearance pane overflows (the scroll edge needs content to scroll)
$p = Start-Gallery @("--page", "settings", "--size", "940,420") $log @{ NUK_GALLERY_QUIT_MS = 180000 }
function Profile([double]$x0, [double]$y0, [double]$x1, [double]$y1, [int]$n) {
    $r = Send-Control $p ("profile {0} {1} {2} {3} {4}" -f [int][math]::Round($x0), [int][math]::Round($y0), [int][math]::Round($x1), [int][math]::Round($y1), $n)
    if (-not $r -or -not $r.ok) { throw "profile: $($r.error)" }
    return $r.result.samples
}
function Geom([string]$name) {
    $g = Send-Control $p "geom $name"
    if (-not $g -or -not $g.ok) { throw "geom ${name}: $($g.error)" }
    return $g.result
}
# the page colour: bg over the typical Mica fallback of a quiet (inactive) window, per channel, 8-bit (spike S6)
$pageColour = @{ "liquid-dark" = @(0x14, 0x15, 0x17); "liquid-light" = @(0xf4, 0xf5, 0xf7) }
try {
    $h = Wait-MainWindow $p
    Check "objective: main window opens" ($h -ne [IntPtr]::Zero)
    $scale = (Send-Control $p "ping").result.scale
    foreach ($theme in "liquid-dark", "liquid-light") {
        $null = Send-Control $p "theme $theme"; Start-Sleep -Milliseconds 500
        # (b) the scroll edge: the Settings page, Appearance, unscrolled and scrolled by 40 px (the first section's box is under the band)
        foreach ($state in "default", "scrolled") {
            $null = Send-Control $p "demo settings $state"; Start-Sleep -Milliseconds 900
            $g = Geom "settings-page"
            $x = $g.x + $g.w / 2
            $y0 = $g.y + 48 * $scale
            # unscrolled: 90 rows, so the page's content (its first section) is in the profile too; scrolled: the 40 rows of the band
            $rows = if ($state -eq "default") { 90 } else { 40 }
            $s = Profile $x ($y0 + 1) $x ($y0 + $rows * $scale) $rows
            $first = $s[0]
            $drift = ($s[0..23] | ForEach-Object { [math]::Abs($_[0] - $first[0]) } | Measure-Object -Maximum).Maximum
            if ($state -eq "default") {
                Check "(b) $theme unscrolled: no scroll edge (the 24 rows under the bar are one colour)" ($drift -le 2) ("drift " + (F $drift) + " LSB")
                # "one colour" is also true of an empty page: the page must have content under those rows (its first section's box steps by at least 4 LSB)
                $content = ($s | ForEach-Object { [math]::Max([math]::Abs($_[0] - $first[0]), [math]::Max([math]::Abs($_[1] - $first[1]), [math]::Abs($_[2] - $first[2]))) } | Measure-Object -Maximum).Maximum
                Check "(b) $theme unscrolled: the page has content under the uniform rows (the profile steps by at least 4 LSB within 90 rows)" ($content -ge 4) ("largest step from the first row " + (F $content) + " LSB")
            } else {
                $e = $pageColour[$theme]
                $diff = (0..2 | ForEach-Object { [math]::Abs($first[$_] - $e[$_]) } | Measure-Object -Maximum).Maximum
                Check "(b) $theme scrolled: the edge starts at the page colour (first row within 3 LSB of $($e -join ','))" ($diff -le 3) ("first row ($([int]$first[0]),$([int]$first[1]),$([int]$first[2])), max diff " + (F $diff))
                Check "(b) $theme scrolled: the edge falls off to the content (the band spans at least 4 LSB)" ($drift -ge 4) ("drift " + (F $drift) + " LSB")
            }
        }
    }
} finally {
    Stop-Gallery $p
}
# (d) light hairline: across the left edge of each standard-button-shaped control the step is at least 8 LSB: the "Open Folder" button and the
# Theme pop-up button (the Select trigger) of the Settings page, on a light section; the "View" pull-down button (MenuButton) of the Menu page.
# A taller window (940 x 700), so the Theme Files section is on screen without scrolling.
function Check-Edge([string]$what, [string]$geom) {
    $g = Geom $geom
    $yc = $g.y + $g.h / 2
    $s = Profile ($g.x - 8 * $scale) $yc ($g.x + 8 * $scale) $yc 33
    $steps = 1..($s.Count - 1) | ForEach-Object { [math]::Max([math]::Abs($s[$_][0] - $s[$_ - 1][0]), [math]::Max([math]::Abs($s[$_][1] - $s[$_ - 1][1]), [math]::Abs($s[$_][2] - $s[$_ - 1][2]))) }
    $span = 0..2 | ForEach-Object { $c = $_; ($s | ForEach-Object { $_[$c] } | Measure-Object -Maximum -Minimum) } | ForEach-Object { $_.Maximum - $_.Minimum } | Measure-Object -Maximum
    "light $what edge samples (R): " + (($s | ForEach-Object { [int]$_[0] }) -join " ")
    $largest = ($steps | Measure-Object -Maximum).Maximum
    Check "(d) light theme: $what has an edge that steps by at least 8 LSB between its surroundings and its body (largest single step $largest, largest swing $($span.Maximum))" (($largest -ge 8) -or ($span.Maximum -ge 8)) ""
}
$p = Start-Gallery @("--page", "settings", "--size", "940,700") (Join-Path $Scratch "check-hig-hairline.log") @{ NUK_GALLERY_QUIT_MS = 120000 }
try {
    $h = Wait-MainWindow $p
    Check "objective (d): main window opens" ($h -ne [IntPtr]::Zero)
    $scale = (Send-Control $p "ping").result.scale
    $null = Send-Control $p "theme liquid-light"; Start-Sleep -Milliseconds 500
    $null = Send-Control $p "demo settings default"; Start-Sleep -Milliseconds 900
    Check-Edge "a standard button" "settings-open-folder"
    Check-Edge "the pop-up button (Select trigger)" "settings-theme-select"
} finally {
    Stop-Gallery $p
}
$p = Start-Gallery @("--page", "menu", "--size", "940,700") (Join-Path $Scratch "check-hig-hairline-menu.log") @{ NUK_GALLERY_QUIT_MS = 120000 }
try {
    $h = Wait-MainWindow $p
    Check "objective (d) menu: main window opens" ($h -ne [IntPtr]::Zero)
    $scale = (Send-Control $p "ping").result.scale
    $null = Send-Control $p "theme liquid-light"; Start-Sleep -Milliseconds 500
    $null = Send-Control $p "demo menu default"; Start-Sleep -Milliseconds 900
    Check-Edge "the pull-down button (MenuButton)" "menu-pulldown"
} finally {
    Stop-Gallery $p
}

# (e) the gallery's own bar at the window's narrow sizes (known issue 2 of WP2: the Dark / Light switch and the Compare button were cropped at 560 px):
# below 760 px the sidebar is hidden and Compare keeps its icon only. The switch and the button must lie inside the bar, left of the three caption
# buttons (46 px each), and not over each other. The sizes: the window's minimum (500) and 560. (Reported by `geom bar-theme-switch` and `geom bar-compare`.)
foreach ($w in 500, 560) {
    $p = Start-Gallery @("--page", "themes", "--size", "$w,640") (Join-Path $Scratch "check-hig-bar-$w.log") @{ NUK_GALLERY_QUIT_MS = 60000 }
    try {
        $h = Wait-MainWindow $p
        Check "objective (e) ${w}: main window opens" ($h -ne [IntPtr]::Zero)
        Start-Sleep -Milliseconds 800
        $scale = (Send-Control $p "ping").result.scale
        $gp = Geom "gallery-page"; $sw = Geom "bar-theme-switch"; $cb = Geom "bar-compare"
        $captions = ($gp.x + $gp.w) - 3 * 46 * $scale
        Check "(e) $w px: the Dark / Light switch is inside the bar and left of the Compare button" (($sw.x -ge 0) -and (($sw.x + $sw.w) -le ($cb.x + 1))) "switch x $([int]$sw.x) to $([int]($sw.x + $sw.w)), compare from $([int]$cb.x)"
        Check "(e) $w px: the Compare button ends before the caption buttons (it is not cropped)" (($cb.x + $cb.w) -le ($captions + 1)) "compare to $([int]($cb.x + $cb.w)), captions from $([int]$captions)"
        Check "(e) $w px: below 760 px Compare is an icon-only button (at most 40 px)" ($cb.w -le 40 * $scale) "$([int]$cb.w) px"
    } finally {
        Stop-Gallery $p
    }
}
# ---- 3. the cost of glass on the Typical screen ---------------------------------------------------------------------------------
"==== cost: glass full vs off on the Typical screen (default state: the Add Filter menu and a toast) ===="
$perfExe = $env:NUK_PERF_EXE
if (-not $perfExe) {
    # built into the normal target\release; the exe is copied to target\gui-test\ (build-test-gallery.ps1)
    try { $perfExe = Build-TestGallery $Root -Release } catch { "(the release build failed: $_)" }
}
Check "perf: a release gallery with the test channel is there" ($perfExe -and (Test-Path $perfExe)) "$perfExe"
if ($perfExe -and (Test-Path $perfExe)) {
    $Exe = $perfExe
    $log2 = Join-Path $Scratch "check-hig-perf.log"
    $p = Start-Gallery @("--page", "typical", "--size", "880,700") $log2 @{ NUK_GALLERY_QUIT_MS = 300000 }
    $toastKept = $true
    function Measure-Once([string]$mode) {
        $null = Send-Control $p "glass $mode"
        Start-Sleep -Milliseconds 300
        # the toast must still be on screen while the frames are timed: show it again and hold it (no timer while held)
        $null = Send-Control $p "demo-cmd typical toast"
        $null = Send-Control $p "demo-cmd toast hold on"
        Start-Sleep -Milliseconds 300
        $r = Send-Control $p "perf 300" 90000
        if (-not $r -or -not $r.ok) { throw "perf failed: $($r.error)" }
        $v = (Send-Control $p "demo-cmd toast view").result
        if (-not $v.open) { $script:toastKept = $false }
        return $r.result
    }
    try {
        $null = Wait-MainWindow $p
        Start-Sleep -Milliseconds 800
        $null = Send-Control $p "theme liquid-dark"
        $null = Send-Control $p "demo typical default"
        Start-Sleep -Milliseconds 1200
        # 1 warm-up and 5 interleaved rounds of full and off; the delta is the mean p95 of full minus the mean p95 of off
        $f95 = @(); $o95 = @(); $f50 = @(); $o50 = @()
        $null = Measure-Once "full"
        foreach ($round in 1..5) {
            $a = Measure-Once "full"
            $b = Measure-Once "off"
            $f95 += $a.p95_ms; $o95 += $b.p95_ms; $f50 += $a.p50_ms; $o50 += $b.p50_ms
            "[release] round ${round}: full p50 $(F $a.p50_ms) p95 $(F $a.p95_ms) ms   off p50 $(F $b.p50_ms) p95 $(F $b.p95_ms) ms   frames $($a.frames)/$($b.frames)"
        }
        $null = Send-Control $p "glass full"
        $mf = ($f95 | Measure-Object -Average).Average
        $mo = ($o95 | Measure-Object -Average).Average
        $diffs = 0..4 | ForEach-Object { $f95[$_] - $o95[$_] } | Sort-Object
        "[release] p95 full (mean of 5) $(F $mf) ms, p95 off $(F $mo) ms, delta $(F ($mf - $mo)) ms (per round: $((@($diffs) | ForEach-Object { F $_ }) -join ' '); median $(F $diffs[2]) ms); p50 full $(F (($f50 | Measure-Object -Average).Average)) ms, off $(F (($o50 | Measure-Object -Average).Average)) ms"
        $delta = $mf - $mo
        Check "perf: p95(full) - p95(off) <= 1.0 ms on the Typical screen (release build)" ($delta -le 1.0) "$(F $delta) ms"
        Check "perf: the toast stayed on screen during the timed frames" $toastKept
        "blurred surfaces on the Typical screen (default): 2 (the Add Filter menu and the toast); the sidebar, the toolbar groups, the latency track, the cards and the buttons are lite (no backdrop blur)"
    } finally {
        Stop-Gallery $p
    }
}

# ---- 4. every page of section 8.3 has its pictures ------------------------------------------------------------------------------
"==== pictures of section 8.3 ===="
# one page per row of the page list of 8.3 (the Phase 2 Shell page has no HIG picture); a page counts when some <page>-<state>.png of
# this run and its -compare twin exist above 10 KB (the -narrow and -wide variants are checked by their own scripts)
$pages83 = @("themes", "tokens", "type", "glass", "icon", "button", "switch", "toggle-row", "checkbox", "radio", "slider", "segmented", "select",
    "text-field", "search-field", "color-field", "meter", "popover", "menu", "toast", "tooltip", "dialog", "sheet", "title-bar", "sidebar", "form",
    "tabs", "drawer", "card", "banner", "reorder-list", "typical", "settings", "theme-editor")
$missing = @(); $stale = @()
foreach ($page in $pages83) {
    $own = @(Get-ChildItem -Path $ShotsHig -Filter "$page-*.png" -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch "-compare\.png$" -and $_.Length -gt 10240 -and $_.Name -match "^$([regex]::Escape($page))-[a-z0-9-]+\.png$" })
    # a picture counts when it and its -compare twin were both written by this run
    $fresh = @($own | Where-Object {
        $twin = Join-Path $ShotsHig ($_.BaseName + "-compare.png")
        $_.LastWriteTime -ge $started -and (Test-Path $twin) -and (Get-Item $twin).Length -gt 10240 -and (Get-Item $twin).LastWriteTime -ge $started
    })
    if ($own.Count -eq 0) { $missing += $page } elseif ($fresh.Count -eq 0) { $stale += $page }
}
Check "every page of 8.3 has a picture and its -compare twin above 10 KB" ($missing.Count -eq 0) "$($pages83.Count) pages; missing: $($missing -join ', ')"
Check "every one of them was written by this run" ($stale.Count -eq 0) "stale: $($stale -join ', ')"

"==== numbers ===="
$summary
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
