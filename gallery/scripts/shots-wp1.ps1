# Phase 3 WP1: pictures of the pages glass, icon, button and popover, in both themes, through the control channel.
# Quiet, `--compare --size 880,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-3-shots/<page>-<state>.png and <page>-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-wp1.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the popover demo reports its opened event, and
# run-watched.ps1 exits 0 (no foreground, window or cursor-clip change). Build first:
#   cargo build -p nuk-gallery --features test-control
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms): longer than motion.slow (300) for the popovers, which open from a timer
$steps = @(
    @("glass", "default", 500), @("glass", "measure", 500), @("glass", "perf-regular-6", 500), @("glass", "perf-lite-20", 500),
    @("icon", "default", 500), @("button", "default", 500), @("button", "tooltip", 900),
    @("popover", "default", 500), @("popover", "open-start", 900), @("popover", "open-end", 900), @("popover", "open-flip", 900)
)

$log = Join-Path $Scratch "shots-wp1.log"
$p = Start-Gallery @("--compare", "--page", "glass", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 120000 }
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
        $null = Send-Control $p "events clear"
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
        if ($page -eq "popover" -and $state -like "open-*") {
            $which = $state.Substring(5)
            $ev = Send-Control $p "events"
            $opened = @($ev.result.events | Where-Object { $_.page -eq "popover" -and $_.name -eq "opened" -and $_.value -eq $which })
            Check "popover $which reported opened" ($opened.Count -ge 1) "events=$(@($ev.result.events).Count)"
        }
    }

    # a live demo command: the toggle button flips and reports
    $null = Send-Control $p "demo button default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $null = Send-Control $p "demo-cmd button click save"
    $null = Send-Control $p "demo-cmd button click toggle"
    Start-Sleep -Milliseconds 200
    $ev = Send-Control $p "events"
    $names = @($ev.result.events | ForEach-Object { "$($_.name):$($_.value)" })
    Check "button demo-cmd reports clicked:save and toggled:on" (($names -contains "clicked:save") -and ($names -contains "toggled:on")) ($names -join ",")
    # the tooltip bubble from code (a quiet window cannot hover): shown, then hidden
    $r = Send-Control $p "demo-cmd button tooltip show"
    Check "button demo-cmd tooltip show answers" ($r -and $r.ok -and $r.result.tooltip -eq "show")
    $r = Send-Control $p "demo-cmd button tooltip hide"
    Check "button demo-cmd tooltip hide answers" ($r -and $r.ok -and $r.result.tooltip -eq "hide")
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
