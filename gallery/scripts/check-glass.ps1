# Phase 3 WP1: the measurements of phase-3-widgets.md section 4.3, in Liquid Dark and Liquid Light at the window's scale,
# through the control channel (`demo glass measure`, `geom`, `stats`, `profile`, `perf`, `glass`). Quiet, under fg-watch:
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-glass.ps1
# Prints PASS/FAIL per check with the numbers, then the cost table. Build first: cargo build -p nuk-gallery --features test-control
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }
function Lum($c) { return 0.2126 * $c[0] + 0.7152 * $c[1] + 0.0722 * $c[2] }
function F([double]$v) { return ("{0:N2}" -f $v) }

$log = Join-Path $Scratch "check-glass.log"
$p = Start-Gallery @("--page", "glass", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 240000 }

function Geom([string]$name) {
    $r = Send-Control $p "geom $name"
    if (-not $r -or -not $r.ok) { throw "geom ${name}: $($r.error)" }
    return $r.result
}
function Stats([double]$x, [double]$y, [double]$w, [double]$h) {
    $r = Send-Control $p ("stats {0} {1} {2} {3}" -f [int][math]::Round($x), [int][math]::Round($y), [int][math]::Round($w), [int][math]::Round($h))
    if (-not $r -or -not $r.ok) { throw "stats: $($r.error)" }
    return $r.result
}
function Profile([double]$x0, [double]$y0, [double]$x1, [double]$y1, [int]$n) {
    $r = Send-Control $p ("profile {0} {1} {2} {3} {4}" -f [int][math]::Round($x0), [int][math]::Round($y0), [int][math]::Round($x1), [int][math]::Round($y1), $n)
    if (-not $r -or -not $r.ok) { throw "profile: $($r.error)" }
    return $r.result.samples
}

# the interior colour a regular tile must have over a white backdrop: alpha * tint + (1 - alpha) * 255 (sRGB-encoded blend)
$expected = @{
    "liquid-dark"  = @{ tint = @(0x12, 0x18, 0x21); alpha = 0xc7 / 255.0; shadow = 10 }
    "liquid-light" = @{ tint = @(0xf6, 0xf8, 0xfb); alpha = 0xcc / 255.0; shadow = 5 }
}
$perfRows = @()
try {
    $h = Wait-MainWindow $p
    Check "main window opens" ($h -ne [IntPtr]::Zero)
    $r = Send-Control $p "ping"
    "scale $($r.result.scale)"
    $null = Send-Control $p "demo glass measure"
    Start-Sleep -Milliseconds 600

    foreach ($theme in "liquid-dark", "liquid-light") {
        "---- $theme ----"
        $r = Send-Control $p "theme $theme"
        Check "$theme selected" ($r -and $r.ok)
        Start-Sleep -Milliseconds 500
        $scale = (Send-Control $p "ping").result.scale
        $e = $expected[$theme]

        # 1. shadow-through: the interior (below the sheen, away from the rim) is the plain tint over white
        $w = Geom "regular-white"
        $s = Stats ($w.x + 0.2 * $w.w) ($w.y + 0.55 * $w.h) (0.6 * $w.w) (0.3 * $w.h)
        $want = $e.tint | ForEach-Object { $e.alpha * $_ + (1 - $e.alpha) * 255 }
        $diff = 0..2 | ForEach-Object { $s.mean[$_] - $want[$_] }
        $max = ($diff | ForEach-Object { [math]::Abs($_) } | Measure-Object -Maximum).Maximum
        Check "$theme shadow-through gone: interior within 3 LSB of alpha*tint+(1-alpha)*white" ($max -le 3) ("mean=({0},{1},{2}) expected=({3},{4},{5}) maxdiff={6}" -f (F $s.mean[0]), (F $s.mean[1]), (F $s.mean[2]), (F $want[0]), (F $want[1]), (F $want[2]), (F $max))

        # 2. the shadow is still there: 12 px below the bottom edge is darker than 60 px below
        $cx = $w.x + $w.w / 2
        $near = Stats ($cx - 20 * $scale) ($w.y + $w.h + 12 * $scale) (40 * $scale) (2 * $scale)
        $far = Stats ($cx - 20 * $scale) ($w.y + $w.h + 60 * $scale) (40 * $scale) (2 * $scale)
        $dark = (Lum $far.mean) - (Lum $near.mean)
        Check "$theme shadow still there: 12 px below >= $($e.shadow) LSB darker than 60 px below" ($dark -ge $e.shadow) ("near={0} far={1} diff={2}" -f (F (Lum $near.mean)), (F (Lum $far.mean)), (F $dark))

        # 3. no light wedge at the corners: along the outward diagonal, no sample is brighter than both neighbours by > 6 LSB
        $wedge = 0.0
        $reach = [int](30 * $scale)
        $inset = [int](6 * $scale)
        foreach ($c in @(@($w.x, $w.y, -1, -1), @(($w.x + $w.w), $w.y, 1, -1), @($w.x, ($w.y + $w.h), -1, 1), @(($w.x + $w.w), ($w.y + $w.h), 1, 1))) {
            $x0 = $c[0] - $c[2] * $inset; $y0 = $c[1] - $c[3] * $inset
            $x1 = $c[0] + $c[2] * $reach; $y1 = $c[1] + $c[3] * $reach
            $n = $inset + $reach + 1
            $samples = Profile $x0 $y0 $x1 $y1 $n
            $l = $samples | ForEach-Object { Lum $_ }
            for ($i = 1; $i -lt $n - 1; $i++) {
                $bump = $l[$i] - [math]::Max($l[$i - 1], $l[$i + 1])
                if ($bump -gt $wedge) { $wedge = $bump }
            }
        }
        Check "$theme no light corner wedge (largest bump over both neighbours <= 6 LSB)" ($wedge -le 6) ("largest bump {0}" -f (F $wedge))

        # the corner notch (inside the box, outside the rounded corner) is drawn separately from the shadow strips:
        # at each corner it must be as dark as the strip beside it and the strip below/above it (no step > 6 LSB)
        $step = 0.0
        $px = [int][math]::Max(2, [math]::Round(2 * $scale))
        foreach ($c in @(@($w.x, $w.y, -1, -1), @(($w.x + $w.w), $w.y, 1, -1), @($w.x, ($w.y + $w.h), -1, 1), @(($w.x + $w.w), ($w.y + $w.h), 1, 1))) {
            $n = Lum (Stats ($c[0] - $c[2] * $px) ($c[1] - $c[3] * $px) 1 1).mean
            $side = Lum (Stats ($c[0] + $c[2] * $px) ($c[1] - $c[3] * $px) 1 1).mean
            $vert = Lum (Stats ($c[0] - $c[2] * $px) ($c[1] + $c[3] * $px) 1 1).mean
            $step = [math]::Max($step, [math]::Max([math]::Abs($n - $side), [math]::Abs($n - $vert)))
        }
        Check "$theme corner notches match the shadow strips beside them (step <= 6 LSB)" ($step -le 6) ("largest step {0}" -f (F $step))

        # 4. the rim is a gradient: across the left edge over the grey patch (mean of a tall strip per column)
        $g = Geom "regular-grey"
        $cols = @()
        $count = [int][math]::Max(9, [math]::Round(9 * $scale))
        for ($k = 0; $k -lt $count; $k++) {
            $st = Stats ($g.x + $k) ($g.y + 0.25 * $g.h) 1 (0.5 * $g.h)
            $cols += (Lum $st.mean)
        }
        $steps = 0..($count - 2) | ForEach-Object { $cols[$_ + 1] - $cols[$_] }
        $total = [math]::Abs($cols[$count - 1] - $cols[0])
        # the rim is the extreme at the edge and the interior the plateau: look at the stretch up to the largest change
        $sign = [math]::Sign($cols[$count - 1] - $cols[0])
        $mono = 0
        foreach ($d in $steps) { if ($d * $sign -ge -0.4) { $mono++ } else { break } }
        $maxStep = ($steps | ForEach-Object { [math]::Abs($_) } | Measure-Object -Maximum).Maximum
        $share = if ($total -gt 0) { $maxStep / $total } else { 1 }
        Check "$theme rim gradient: >= 3 monotonic samples, no step > 60% of the total, total 6..40 LSB" (($mono -ge 3) -and ($share -le 0.6) -and ($total -ge 6) -and ($total -le 40)) ("columns=" + (($cols | ForEach-Object { F $_ }) -join " ") + " monotonic=$mono share=$(F $share) total=$(F $total)")

        # 5. blur first: the stripes under a regular tile lose their detail against a tile with the same tint and no blur
        $rg = Geom "regular-stripes"
        $bg = Geom "blur0-stripes"
        $withBlur = Stats ($rg.x + 0.15 * $rg.w) ($rg.y + 0.2 * $rg.h) (0.7 * $rg.w) (0.6 * $rg.h)
        $noBlur = Stats ($bg.x + 0.15 * $bg.w) ($bg.y + 0.2 * $bg.h) (0.7 * $bg.w) (0.6 * $bg.h)
        # the stripe variance (mean of the three channels' variances) and, for information, the variance of the Laplacian
        # (the noise tile sets a floor under it: about 20 x sigma^2)
        $vb = ($withBlur.var | Measure-Object -Average).Average
        $vn = ($noBlur.var | Measure-Object -Average).Average
        $drop = if ($vn -gt 0) { 1 - $vb / $vn } else { 0 }
        $lapDrop = if ($noBlur.laplacian_var -gt 0) { 1 - $withBlur.laplacian_var / $noBlur.laplacian_var } else { 0 }
        Check "$theme blur first: stripe variance drops >= 90% against a blur-0 tile" ($drop -ge 0.9) ("variance {0} vs {1} -> drop {2}%; (info) laplacian var {3} vs {4} -> drop {5}%" -f (F $vb), (F $vn), (F (100 * $drop)), (F $withBlur.laplacian_var), (F $noBlur.laplacian_var), (F (100 * $lapDrop)))
    }

    # 6. cost: A/B glass full vs off, interleaved, on the perf boards of the glass page
    "---- cost (Liquid Dark, glass full vs off, interleaved) ----"
    $null = Send-Control $p "theme liquid-dark"
    foreach ($state in @(@("perf-regular-6", 6), @("perf-regular-6-flat", 6), @("perf-regular-30", 30), @("perf-lite-20", 20))) {
        $null = Send-Control $p "demo glass $($state[0])"
        Start-Sleep -Milliseconds 700
        $full = @(); $off = @()
        foreach ($round in 1..3) {
            $null = Send-Control $p "glass full"; Start-Sleep -Milliseconds 300
            $a = Send-Control $p "perf 300" 60000
            $null = Send-Control $p "glass off"; Start-Sleep -Milliseconds 300
            $b = Send-Control $p "perf 300" 60000
            if (-not $a -or -not $a.ok -or -not $b -or -not $b.ok) { throw "perf failed: $($a.error) $($b.error)" }
            $full += $a.result.p50_ms; $off += $b.result.p50_ms
        }
        $null = Send-Control $p "glass full"
        $mf = ($full | Measure-Object -Average).Average
        $mo = ($off | Measure-Object -Average).Average
        $perRow = [pscustomobject]@{ state = $state[0]; surfaces = $state[1]; full_p50_ms = $mf; off_p50_ms = $mo; per_surface_ms = ($mf - $mo) / $state[1] }
        $perfRows += $perRow
        "{0}: full p50 {1} ms (runs {2}), off p50 {3} ms (runs {4}), per surface {5} ms" -f $state[0], (F $mf), (($full | ForEach-Object { F $_ }) -join " "), (F $mo), (($off | ForEach-Object { F $_ }) -join " "), (F $perRow.per_surface_ms)
    }
    $reg = $perfRows | Where-Object state -eq "perf-regular-6"
    $flat = $perfRows | Where-Object state -eq "perf-regular-6-flat"
    $lite = $perfRows | Where-Object state -eq "perf-lite-20"
    $many = $perfRows | Where-Object state -eq "perf-regular-30"
    $shadowOnly = $reg.per_surface_ms - $flat.per_surface_ms
    # the slope against the number of surfaces (30 against 6, glass full): what one more surface adds
    $slope = ($many.full_p50_ms - $reg.full_p50_ms) / 24
    Check "cost: one more regular elevated surface (30 against 6) <= 0.15 ms" ($slope -le 0.15) ("{0} ms (p50 {1} ms with 30, {2} ms with 6)" -f (F $slope), (F $many.full_p50_ms), (F $reg.full_p50_ms))
    Check "cost: a regular elevated surface <= 0.15 ms (full against off)" ($reg.per_surface_ms -le 0.15) ("{0} ms" -f (F $reg.per_surface_ms))
    Check "cost: the outside shadow alone <= 0.05 ms per surface" ($shadowOnly -le 0.05) ("{0} ms (regular elevated {1} - regular flat {2})" -f (F $shadowOnly), (F $reg.per_surface_ms), (F $flat.per_surface_ms))
    Check "cost: a lit lite surface <= 0.03 ms" ($lite.per_surface_ms -le 0.03) ("{0} ms" -f (F $lite.per_surface_ms))
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
