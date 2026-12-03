# Phase 3 WP2: pictures of the pages switch, toggle-row, slider, meter, text-field and segmented, in both themes,
# through the control channel, and the live-demo commands of each page.
# Quiet, `--compare --size 880,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-3-shots/<page>-<state>.png and <page>-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-wp2.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, every demo command reports its event, and
# run-watched.ps1 exits 0 (no foreground, window or cursor-clip change). run-watched.ps1 builds the test-control gallery.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms): longer than motion.slow (300); the progress page runs its animation
$steps = @(
    @("switch", "default", 500), @("switch", "disabled", 500),
    @("toggle-row", "default", 500), @("toggle-row", "disabled", 500),
    @("slider", "default", 500), @("slider", "disabled", 500),
    @("meter", "default", 500), @("meter", "peaks", 500), @("meter", "progress", 500),
    @("text-field", "default", 500), @("text-field", "disabled", 500),
    @("segmented", "default", 500), @("segmented", "disabled", 500)
)

# live-demo commands: page, command line (after `demo-cmd <page>`), the event that must arrive (name, value)
$cmds = @(
    @("switch", "flip denoise", "toggled", "denoise:on"),
    @("switch", "flip gate", "toggled", "gate:off"),
    @("toggle-row", "flip startup", "toggled", "startup:on"),
    @("toggle-row", "flip tray", "toggled", "tray:off"),
    @("slider", "set gain 5", "set", "gain:5 dB"),
    @("slider", "set mix 0.7", "set", "mix:0.7"),
    @("text-field", "set search hello world", "text", "search:hello world"),
    @("text-field", "set name Fresh", "text", "name:Fresh"),
    @("segmented", "select high", "selected", "mode:high")
)

$log = Join-Path $Scratch "shots-wp2.log"
$p = Start-Gallery @("--compare", "--page", "switch", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 180000 }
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
    Start-Sleep -Milliseconds 800

    foreach ($s in $steps) {
        $page, $state, $wait = $s
        $r = Send-Control $p "demo $page $state"
        Check "demo $page $state" ($r -and $r.ok -and $r.result.state -eq $state)
        Start-Sleep -Milliseconds $wait
        $name = "$page-$state.png"
        $r = Send-Control $p "shot $(Join-Path $Shots3 $name)"
        Check "shot $name" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
        foreach ($f in @($r.result.files)) {
            $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
            Check "picture $(Split-Path -Leaf $f.path) > 10 KB" ($len -gt 10240) "$len bytes"
        }
    }

    # the live demos: a command from code, and the event the page reports
    foreach ($c in $cmds) {
        $page, $line, $evName, $evValue = $c
        $null = Send-Control $p "demo $page default"
        Start-Sleep -Milliseconds 400
        $null = Send-Control $p "events clear"
        $r = Send-Control $p "demo-cmd $page $line"
        Check "demo-cmd $page $line" ($r -and $r.ok) "$($r.error)"
        Start-Sleep -Milliseconds 250
        $ev = Send-Control $p "events"
        $names = @($ev.result.events | Where-Object { $_.page -eq $page } | ForEach-Object { "$($_.name):$($_.value)" })
        Check "$page reported $evName=$evValue" ($names -contains "${evName}:${evValue}") ($names -join " | ")
    }
    # the meter has no events: the command only has to be accepted, and a bad value refused
    $null = Send-Control $p "demo meter default"
    Start-Sleep -Milliseconds 400
    $r = Send-Control $p "demo-cmd meter level 0.3"
    Check "demo-cmd meter level 0.3" ($r -and $r.ok) "$($r.error)"
    $r = Send-Control $p "demo-cmd meter level 7"
    Check "demo-cmd meter level 7 is refused" ($r -and -not $r.ok) "$($r.error)"
    Start-Sleep -Milliseconds 300
    $r = Send-Control $p "shot $(Join-Path $Shots3 'meter-level-low.png')"
    Check "shot meter-level-low.png" ($r -and $r.ok -and @($r.result.files).Count -eq 2)
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
