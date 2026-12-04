# Phase 3 acceptance (WP6): every package's pictures, the typical screen, and the cost of glass on it.
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-phase3.ps1
# run-watched.ps1 builds the test-control gallery and watches the foreground; this script
#   1. runs shots-wp1.ps1 .. shots-wp5.ps1 in sequence (each starts its own gallery process, quiet, `--compare`),
#   2. takes the pictures of the typical page (7 states, both themes) and drives its live demo (move, add, remove + Undo,
#      collapse, the popups) through `demo-cmd` and `events`,
#   3. measures the cost of glass on the typical page: `perf 300` with `glass full` and with `glass off`, interleaved,
#      5 rounds, on the debug gallery (information) and on a release build with the test channel (the pass).
#      Pass: p95(full) - p95(off) <= 1.0 ms (phase-3-widgets.md section 10),
#   4. checks that every row of section 8.3 has <page>-<state>.png and <page>-<state>-compare.png (above 10 KB, written
#      by this run), prints "N check(s) failed", and throws when N > 0.
# NUK_PERF_EXE (optional): a release gallery exe with the test channel to use for step 3 instead of building one into
# target\release, copied to target\gui-test (a debug build inflates the per-frame time of everything; the release number is the realistic one).
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$ScriptsDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$fail = 0
$started = Get-Date
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }
function F([double]$v) { return ("{0:N2}" -f $v) }

# ---- 1. the packages' own picture scripts -------------------------------------------------------------------------------
foreach ($n in 1..5) {
    $name = "shots-wp$n.ps1"
    "==== $name ===="
    $lines = [System.Collections.Generic.List[string]]::new()
    $threw = $false
    try {
        & (Join-Path $ScriptsDir $name) *>&1 | ForEach-Object { $s = "$_"; $lines.Add($s); $s }
    } catch {
        $threw = $true
        "  ($name threw: $_)"
    }
    $failed = @($lines | Where-Object { $_ -match "^FAIL " }).Count
    $closing = @($lines | Where-Object { $_ -match "^\d+ check\(s\) failed" }) | Select-Object -Last 1
    # the script's own count ("N check(s) failed") may be larger than the FAIL lines it printed: take the larger of the two
    if ($closing -match "^(\d+) check\(s\) failed") { $failed = [math]::Max($failed, [int]$Matches[1]) }
    # a script that died before its closing line, or threw with no FAIL line, counts as one failure
    if (-not $closing -or ($threw -and $failed -eq 0)) { $failed = [math]::Max($failed, 1) }
    if ($failed -eq 0) { "PASS $name passes" } else { $fail += $failed; "FAIL $name  $failed failed check(s)" }
}

# ---- 2. the typical page ------------------------------------------------------------------------------------------------
"==== typical page ===="
$typicalStates = @("calm", "default", "select", "menu", "dialog", "devices", "settings")   # the page starts in default: a change is needed for its events
$log = Join-Path $Scratch "check-phase3.log"
$p = Start-Gallery @("--compare", "--page", "typical", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 240000 }
function Events([string]$page) {
    $ev = Send-Control $p "events"
    return @($ev.result.events | Where-Object { $_.page -eq $page } | ForEach-Object { "$($_.name):$($_.value)" })
}
function Rows() {
    $r = Send-Control $p "demo-cmd typical rows"
    return @($r.result.rows)
}
try {
    $h = Wait-MainWindow $p
    Check "typical: main window opens" ($h -ne [IntPtr]::Zero)
    $two = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 8000 -and -not $two) {
        $r = Send-Control $p "ping"
        if (@($r.result.windows).Count -eq 2) { $two = $r.result } else { Start-Sleep -Milliseconds 100 }
    }
    Check "typical: two windows (dark main, light compare)" ($null -ne $two) "scale=$($two.scale)"
    Start-Sleep -Milliseconds 800

    foreach ($state in $typicalStates) {
        $null = Send-Control $p "events clear"
        $r = Send-Control $p "demo typical $state"
        Check "demo typical $state" ($r -and $r.ok -and $r.result.state -eq $state)
        Start-Sleep -Milliseconds 1000      # the popups open from an 80 ms timer, then fade in over motion.fast
        $file = "typical-$state.png"
        $r = Send-Control $p "shot $(Join-Path $Shots3 $file)" 30000
        Check "shot $file" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
        # the sidebar header, left of the page (a pixel 20 px inside the right edge of the gallery sidebar, in the bar's 48 px above it; the
        # place comes from `geom gallery-sidebar`, not from a fixed position): the dark window is dark and the light window is light (a compare
        # window shot before its backdrop was ready came out grey in a scratch run)
        $sbg = (Send-Control $p "geom gallery-sidebar").result
        foreach ($f in @($r.result.files)) {
            try {
                Add-Type -AssemblyName System.Drawing
                $bmp = [System.Drawing.Bitmap]::FromFile($f.path)
                $px = $bmp.GetPixel([int]($sbg.x + $sbg.w - 20 * $two.scale), [int]($sbg.y - 24 * $two.scale)).R
                $bmp.Dispose()
                $light = $f.path -like "*-compare.png"
                Check "$(Split-Path -Leaf $f.path): $(if ($light) { 'light' } else { 'dark' }) window painted as such (sidebar header red channel $px)" $(if ($light) { $px -ge 230 } else { $px -le 60 })
            } catch { Check "$(Split-Path -Leaf $f.path): readable picture" $false "$_" }
        }
        $ev = Events "typical"
        if ($state -eq "default") { Check "typical default opened the Add Filter menu" ($ev -contains "opened:add-filter") ($ev -join ",") }
        if ($state -eq "dialog") { Check "typical dialog opened the remove confirm" ($ev -contains "opened:remove-dialog") ($ev -join ",") }
        $tev = @((Send-Control $p "events").result.events | Where-Object { $_.page -eq "toast" } | ForEach-Object { "$($_.name):$($_.value)" })
        if ($state -eq "default") { Check "typical default shows the toast with Undo" ($tev -contains "shown:Removed Compressor from the chain") ($tev -join ",") }
    }

    # the live demo: every command answers and its event arrives
    $null = Send-Control $p "demo typical calm"
    Start-Sleep -Milliseconds 700
    $null = Send-Control $p "events clear"
    $r = Rows
    Check "typical chain starts as denoise, gate, limiter" ((($r | ForEach-Object { $_.kind }) -join ",") -eq "denoise,gate,limiter") (($r | ForEach-Object { $_.kind }) -join ",")

    $r = Send-Control $p "demo-cmd typical move 0 2"
    Start-Sleep -Milliseconds 300
    $order = (@($r.result.rows) | ForEach-Object { $_.kind }) -join ","
    Check "typical move 0 2 gives gate,limiter,denoise" ($order -eq "gate,limiter,denoise") $order
    Check "typical move reports moved:0>2" ((Events "typical") -contains "moved:0>2")
    $moved = @(@($r.result.rows) | Where-Object { $_.kind -eq "denoise" })
    Check "typical keeps a row's state across a move (denoise stays open and on)" ($moved.Count -eq 1 -and $moved[0].open -and $moved[0].on)

    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd typical add gain"
    Start-Sleep -Milliseconds 300
    Check "typical add gain makes 4 rows" (@($r.result.rows).Count -eq 4) "rows=$(@($r.result.rows).Count)"
    Check "typical add reports added:gain" ((Events "typical") -contains "added:gain")
    $r = Send-Control $p "demo-cmd typical add gain"
    Check "typical add gain twice stays at 4 rows" (@($r.result.rows).Count -eq 4)

    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd typical remove 1"
    Start-Sleep -Milliseconds 500
    $names = Events "typical"
    Check "typical remove 1 leaves 3 rows" (@($r.result.rows).Count -eq 3) "rows=$(@($r.result.rows).Count)"
    Check "typical remove reports removed:limiter" ($names -contains "removed:limiter") ($names -join ",")
    $file = Join-Path $Shots3 "typical-removed.png"
    $r = Send-Control $p "shot $file" 30000
    Check "shot typical-removed.png" ($r -and $r.ok)
    $r = Send-Control $p "demo-cmd typical undo"
    Check "typical undo runs the toast's undo" ($r -and $r.ok -and $r.result.ran)
    Start-Sleep -Milliseconds 700
    $r = Rows
    Check "typical undo puts the limiter back at its place (4 rows, limiter second)" (@($r).Count -eq 4 -and $r[1].kind -eq "limiter") (($r | ForEach-Object { $_.kind }) -join ",")
    Check "typical undo reports undone:limiter" ((Events "typical") -contains "undone:limiter")

    $r = Send-Control $p "demo-cmd typical collapse"
    Start-Sleep -Milliseconds 300
    Check "typical collapse folds every card" (@(@($r.result.rows) | Where-Object { $_.open }).Count -eq 0)
    $r = Send-Control $p "demo-cmd typical expand"
    Start-Sleep -Milliseconds 300
    Check "typical expand opens every card" (@(@($r.result.rows) | Where-Object { -not $_.open }).Count -eq 0)

    $null = Send-Control $p "events clear"
    $null = Send-Control $p "demo-cmd typical pane devices"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "demo-cmd typical pane chain"
    Start-Sleep -Milliseconds 400
    $names = Events "typical"
    Check "typical panes change from code (pane:devices, then pane:chain)" (($names -contains "pane:devices") -and ($names -contains "pane:chain")) ($names -join ",")
    $null = Send-Control $p "events clear"
    $null = Send-Control $p "demo typical menu"
    Start-Sleep -Milliseconds 700
    $null = Send-Control $p "demo typical calm"
    Start-Sleep -Milliseconds 700
    $names = Events "typical"
    Check "typical Add Filter menu opens and closes (opened:add-filter, closed:add-filter)" (($names -contains "opened:add-filter") -and ($names -contains "closed:add-filter")) ($names -join ",")

    # ---- 3. the cost of glass on the typical page ----------------------------------------------------------------------
    # The debug gallery (run-watched's build) is timed first for information: a debug build inflates every frame, and its
    # p95 is noisy. The pass is decided on a release build with the test channel (NUK_PERF_EXE, or built here into
    # target\release); if that cannot be built the debug numbers decide.
    "==== cost: glass full vs off on the typical page (default state: the Add Filter menu and a toast) ===="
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
    # 1 warm-up and 5 interleaved rounds of full and off; the delta is the mean p95 of full minus the mean p95 of off
    function Run-AB([string]$label) {
        $null = Send-Control $p "theme liquid-dark"
        $null = Send-Control $p "demo typical default"
        Start-Sleep -Milliseconds 1000
        $f95 = @(); $o95 = @(); $f50 = @(); $o50 = @()
        $null = Measure-Once "full"
        foreach ($round in 1..5) {
            $a = Measure-Once "full"
            $b = Measure-Once "off"
            $f95 += $a.p95_ms; $o95 += $b.p95_ms; $f50 += $a.p50_ms; $o50 += $b.p50_ms
            Write-Host "[$label] round ${round}: full p50 $(F $a.p50_ms) p95 $(F $a.p95_ms) ms   off p50 $(F $b.p50_ms) p95 $(F $b.p95_ms) ms   frames $($a.frames)/$($b.frames)"
        }
        $null = Send-Control $p "glass full"
        $mf = ($f95 | Measure-Object -Average).Average
        $mo = ($o95 | Measure-Object -Average).Average
        $diffs = 0..4 | ForEach-Object { $f95[$_] - $o95[$_] } | Sort-Object
        Write-Host "[$label] p95 full (mean of 5) $(F $mf) ms, p95 off $(F $mo) ms, delta $(F ($mf - $mo)) ms (per round: $((@($diffs) | ForEach-Object { F $_ }) -join ' '); median $(F $diffs[2]) ms); p50 full $(F (($f50 | Measure-Object -Average).Average)) ms, off $(F (($o50 | Measure-Object -Average).Average)) ms"
        return ($mf - $mo)
    }
    $debugDelta = Run-AB "debug build"
    $gateDelta = $debugDelta; $gateLabel = "debug build"
    $perfExe = $env:NUK_PERF_EXE
    if (-not $perfExe) {
        # built into the normal target\release; the exe is copied to target\gui-test\ (build-test-gallery.ps1)
        try { $perfExe = Build-TestGallery $Root -Release } catch { "(the release build failed: the debug numbers decide)" }
    }
    if ($perfExe -and (Test-Path $perfExe)) {
        Stop-Gallery $p
        $Exe = $perfExe
        $log2 = Join-Path $Scratch "check-phase3-perf.log"
        $p = Start-Gallery @("--page", "typical", "--size", "880,700") $log2 @{ NUK_GALLERY_QUIT_MS = 240000 }
        $null = Wait-MainWindow $p
        Start-Sleep -Milliseconds 800
        $gateDelta = Run-AB "release build"
        $gateLabel = "release build"
    }
    Check "perf: p95(full) - p95(off) <= 1.0 ms on the typical page ($gateLabel)" ($gateDelta -le 1.0) "$(F $gateDelta) ms"
    Check "perf: the toast stayed on screen during the timed frames" $toastKept
    "blurred surfaces on the typical page (default): 2 (the Add Filter menu and the toast); the sidebar, the toolbar groups, the cards and the buttons are lite (no backdrop blur: blur 0)"
} finally {
    Stop-Gallery $p
}

# ---- 4. every row of section 8.3 has its pictures -----------------------------------------------------------------------
"==== pictures of section 8.3 ===="
$rows83 = [ordered]@{
    "icon" = @("default"); "button" = @("default", "tooltip")
    "switch" = @("default", "disabled"); "toggle-row" = @("default", "disabled"); "slider" = @("default", "disabled")
    "meter" = @("default", "peaks", "progress"); "text-field" = @("default", "disabled"); "segmented" = @("default", "disabled")
    "select" = @("default", "open", "open-long", "empty")
    "popover" = @("default", "open-start", "open-end", "open-flip")
    "menu" = @("default", "open")
    "toast" = @("default", "toast", "toast-undo", "toast-long")
    "card" = @("default"); "banner" = @("default")
    "dialog" = @("default", "open", "open-busy")
    "title-bar" = @("default", "settings-open")
    "tabs" = @("default", "second")
    "drawer" = @("docked", "overlay")
    "reorder-list" = @("default", "lifted", "dragging")
    "typical" = @("default")
    "glass" = @("default", "perf-regular-6", "perf-lite-20")
}
$missing = @(); $stale = @(); $count = 0
foreach ($page in $rows83.Keys) {
    foreach ($state in $rows83[$page]) {
        foreach ($suffix in @("", "-compare")) {
            $count++
            $f = Join-Path $Shots3 "$page-$state$suffix.png"
            if (-not (Test-Path $f) -or (Get-Item $f).Length -le 10240) { $missing += "$page-$state$suffix.png" }
            elseif ((Get-Item $f).LastWriteTime -lt $started) { $stale += "$page-$state$suffix.png" }
        }
    }
}
Check "every section 8.3 row has <page>-<state>.png and -compare.png above 10 KB" ($missing.Count -eq 0) "$count pictures; missing: $($missing -join ', ')"
Check "every one of them was written by this run" ($stale.Count -eq 0) "stale: $($stale -join ', ')"

"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }


