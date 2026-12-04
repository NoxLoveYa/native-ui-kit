# HIG redesign WP2: pictures of the controls (switch, toggle-row, checkbox, radio, slider, segmented, text-field, search-field,
# color-field, meter with the spinner), in both themes, through the control channel, and the live-demo commands of each page.
# Quiet, `--compare --size 940,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-hig-shots/<page>-<state>.png and <page>-<state>-compare.png
# A second pass at 560 x 640 (HIG risk H-R1: Mono labels in 28 px controls) writes <page>-narrow.png.
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-hig-wp2.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, every demo command reports its event, and run-watched.ps1
# exits 0 (no foreground, window or cursor-clip change). run-watched.ps1 builds the test-control gallery.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms): longer than motion.slow (300); the meter's progress state runs the spinner
$steps = @(
    @("switch", "default", 500), @("switch", "disabled", 500),
    @("toggle-row", "default", 500), @("toggle-row", "disabled", 500),
    @("checkbox", "default", 500), @("checkbox", "disabled", 500),
    @("radio", "default", 500), @("radio", "disabled", 500),
    @("slider", "default", 500), @("slider", "disabled", 500),
    @("segmented", "default", 500), @("segmented", "disabled", 500),
    @("text-field", "default", 500), @("text-field", "disabled", 500),
    @("search-field", "default", 500), @("search-field", "disabled", 500),
    @("color-field", "default", 500),
    @("meter", "default", 500), @("meter", "peaks", 500), @("meter", "progress", 500)
)

# live-demo commands: page, command line (after `demo-cmd <page>`), the event that must arrive (name, value)
$cmds = @(
    @("switch", "flip denoise", "toggled", "denoise:on"),
    @("switch", "flip gate", "toggled", "gate:off"),
    @("toggle-row", "flip startup", "toggled", "startup:on"),
    @("toggle-row", "flip tray", "toggled", "tray:off"),
    @("checkbox", "toggle mute", "toggled", "mute:on"),
    @("checkbox", "toggle a", "toggled", "a:off"),
    @("checkbox", "toggle all", "toggled", "all:on"),
    @("radio", "select mode manual", "selected", "mode:manual"),
    @("radio", "select side right", "selected", "side:right"),
    @("slider", "set gain 5", "set", "gain:5 dB"),
    @("slider", "set mix 0.7", "set", "mix:0.7"),
    @("segmented", "select high", "selected", "mode:high"),
    @("text-field", "set search hello world", "text", "search:hello world"),
    @("text-field", "set name Fresh", "text", "name:Fresh"),
    @("search-field", "type noise floor", "text", "query:noise floor"),
    @("search-field", "clear", "text", "query:")
)

function Open-Pair([string]$logName, [string[]]$extra) {
    $log = Join-Path $Scratch $logName
    return Start-Gallery (@("--compare", "--page", "switch") + $extra) $log @{ NUK_GALLERY_QUIT_MS = 240000 }
}
# One picture pair (the dark main window and the light compare window); a shot can time out under load, so it gets 30 s.
function ShotPair($p, [string]$name) {
    $r = Send-Control $p "shot $(Join-Path $ShotsHig "$name.png")" 30000
    Check "shot $name.png" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
    foreach ($f in @($r.result.files)) {
        $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
        Check "picture $(Split-Path -Leaf $f.path) > 10 KB" ($len -gt 10240) "$len bytes"
    }
}
function Wait-Two($p) {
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
}

$p = Open-Pair "shots-hig-wp2.log" @("--size", "940,700")
try {
    Wait-Two $p

    foreach ($s in $steps) {
        $page, $state, $wait = $s
        $r = Send-Control $p "demo $page $state"
        Check "demo $page $state" ($r -and $r.ok -and $r.result.state -eq $state)
        Start-Sleep -Milliseconds $wait
        ShotPair $p "$page-$state"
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

    # pictures of the states the commands reach: a mixed parent, a search field with text typed in
    $null = Send-Control $p "demo checkbox default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "demo-cmd checkbox toggle a"
    Start-Sleep -Milliseconds 400
    ShotPair $p "checkbox-mixed-parent"
    $null = Send-Control $p "demo search-field default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "demo-cmd search-field type noise"
    Start-Sleep -Milliseconds 400
    ShotPair $p "search-field-typed"

    # bad arguments are refused, not ignored
    $r = Send-Control $p "demo-cmd checkbox toggle nothing"
    Check "demo-cmd checkbox toggle nothing is refused" ($r -and -not $r.ok) "$($r.error)"
    $r = Send-Control $p "demo-cmd radio select mode nope"
    Check "demo-cmd radio select mode nope is refused" ($r -and -not $r.ok) "$($r.error)"
    $r = Send-Control $p "demo-cmd search-field type"
    Check "demo-cmd search-field type (no text) is refused" ($r -and -not $r.ok) "$($r.error)"

    # the meter has no events: the command only has to be accepted, and a bad value refused
    $null = Send-Control $p "demo meter default"
    Start-Sleep -Milliseconds 400
    $r = Send-Control $p "demo-cmd meter level 0.3"
    Check "demo-cmd meter level 0.3" ($r -and $r.ok) "$($r.error)"
    $r = Send-Control $p "demo-cmd meter level 7"
    Check "demo-cmd meter level 7 is refused" ($r -and -not $r.ok) "$($r.error)"
    Start-Sleep -Milliseconds 300
    ShotPair $p "meter-level-low"
} finally {
    Stop-Gallery $p
}

# A second pass at 560 px wide: nothing may overflow its box at the narrow end of the gallery's range.
$p = Open-Pair "shots-hig-wp2-narrow.log" @("--size", "560,640")
try {
    Wait-Two $p
    foreach ($page in "switch", "toggle-row", "checkbox", "radio", "slider", "segmented", "text-field", "search-field", "color-field", "meter") {
        $r = Send-Control $p "demo $page default"
        Check "demo $page default (560 px)" ($r -and $r.ok)
        Start-Sleep -Milliseconds 500
        ShotPair $p "$page-narrow"
    }
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
