# Phase 3 WP5: pictures of the pages tabs, reorder-list and title-bar, in both themes, through the control channel.
# Quiet, `--compare --size 880,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-3-shots/<page>-<state>.png and <page>-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-wp5.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the live demos report their events, and
# run-watched.ps1 exits 0 (no foreground, window or cursor-clip change). run-watched.ps1 builds the test-control gallery.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms): longer than motion.slow (300); the popover and the reorder states are
# applied from a timer of 80 ms
$steps = @(
    @("tabs", "default", 600), @("tabs", "second", 600),
    @("reorder-list", "default", 600), @("reorder-list", "lifted", 900), @("reorder-list", "dragging", 900),
    @("title-bar", "default", 600), @("title-bar", "settings-open", 900)
)

$log = Join-Path $Scratch "shots-wp5.log"
$p = Start-Gallery @("--compare", "--page", "tabs", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 120000 }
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
        if ($page -eq "title-bar" -and $state -eq "settings-open") {
            $ev = Send-Control $p "events"
            $opened = @($ev.result.events | Where-Object { $_.page -eq "title-bar" -and $_.name -eq "opened" -and $_.value -eq "settings" })
            Check "title-bar settings popover reported opened" ($opened.Count -ge 1) "events=$(@($ev.result.events).Count)"
        }
    }

    # live demo commands: each reports its event
    function Events([string]$page) {
        $ev = Send-Control $p "events"
        return @($ev.result.events | Where-Object { $_.page -eq $page } | ForEach-Object { "$($_.name):$($_.value)" })
    }

    $null = Send-Control $p "demo tabs default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd tabs select log"
    Check "demo-cmd tabs select log answers ok" ($r -and $r.ok)
    Start-Sleep -Milliseconds 300
    $names = Events "tabs"
    Check "tabs select reports changed:log" ($names -contains "changed:log") ($names -join ",")
    $r = Send-Control $p "shot $(Join-Path $Shots3 'tabs-log.png')"
    Check "shot tabs-log.png" ($r -and $r.ok)

    $null = Send-Control $p "demo reorder-list default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd reorder-list move 0 2"
    Check "demo-cmd reorder-list move 0 2 answers ok" ($r -and $r.ok)
    $order = (@($r.result.rows) -join ",")
    Check "reorder-list move 0 2 gives Gate,Compressor,Denoise,Equalizer,Limiter" ($order -eq "Gate,Compressor,Denoise,Equalizer,Limiter") $order
    Start-Sleep -Milliseconds 300
    $names = Events "reorder-list"
    Check "reorder-list move reports moved:0>2" ($names -contains "moved:0>2") ($names -join ",")
    $r = Send-Control $p "shot $(Join-Path $Shots3 'reorder-list-moved.png')"
    Check "shot reorder-list-moved.png" ($r -and $r.ok)
    $r = Send-Control $p "demo-cmd reorder-list reset"
    Check "reorder-list reset restores the order" ($r -and $r.ok -and (@($r.result.rows) -join ",") -eq "Denoise,Gate,Compressor,Equalizer,Limiter") ((@($r.result.rows)) -join ",")

    $null = Send-Control $p "demo title-bar default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd title-bar toggle"
    Check "demo-cmd title-bar toggle answers ok" ($r -and $r.ok)
    Start-Sleep -Milliseconds 400
    $names = Events "title-bar"
    Check "title-bar toggle reports opened:settings" ($names -contains "opened:settings") ($names -join ",")
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
