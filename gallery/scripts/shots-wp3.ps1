# Phase 3 WP3: pictures of the pages select, menu, dialog and drawer, in both themes, through the control channel.
# Quiet, `--compare --size 880,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-3-shots/<page>-<state>.png and <page>-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-wp3.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the live demos report their events, and
# run-watched.ps1 exits 0 (no foreground, window or cursor-clip change). run-watched.ps1 builds the test-control gallery.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms): longer than motion.slow (300) for the popups and the drawer slide,
# which open from a timer (80 ms) and one more tick for the focus
$steps = @(
    @("select", "default", 500), @("select", "open", 900), @("select", "open-long", 900), @("select", "empty", 900),
    @("menu", "default", 500), @("menu", "open", 900),
    @("dialog", "default", 500), @("dialog", "open", 900), @("dialog", "open-busy", 900),
    @("drawer", "default", 500), @("drawer", "docked", 900), @("drawer", "overlay", 900)
)

# the events a state must report (page, state, event name, value)
$expect = @{
    "select/open"      = @("opened", "std")
    "select/open-long" = @("opened", "long")
    "select/empty"     = @("opened", "empty")
    "menu/open"        = @("opened", "menu")
    "dialog/open"      = @("opened", "pair")
    "dialog/open-busy" = @("opened", "busy")
    "drawer/docked"    = @("opened", "docked")
    "drawer/overlay"   = @("opened", "overlay")
}

function Shot-State($p, [string]$page, [string]$state, [int]$wait) {
    # a state that opens something starts from the closed page, so that the `opened` event is reported again
    if ($expect.ContainsKey("$page/$state")) {
        $null = Send-Control $p "demo $page default"
        Start-Sleep -Milliseconds 400
    }
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo $page $state"
    Check "demo $page $state" ($r -and $r.ok -and $r.result.state -eq $state)
    Start-Sleep -Milliseconds $wait
    $name = "$page-$state.png"
    $r = Send-Control $p "shot $(Join-Path $Shots3 $name)" 30000
    Check "shot $name" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
    foreach ($f in @($r.result.files)) {
        $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
        Check "picture $(Split-Path -Leaf $f.path) > 10 KB" ($len -gt 10240) "$len bytes"
    }
    $key = "$page/$state"
    if ($expect.ContainsKey($key)) {
        $ev = Send-Control $p "events"
        $want = $expect[$key]
        $hit = @($ev.result.events | Where-Object { $_.page -eq $page -and $_.name -eq $want[0] -and $_.value -eq $want[1] })
        Check "$key reported $($want[0]):$($want[1])" ($hit.Count -ge 1) "events=$(@($ev.result.events | ForEach-Object { "$($_.name):$($_.value)" }) -join ',')"
    }
}

# a live demo command, then the events it must cause (names as "name:value")
function Demo-Cmd($p, [string]$page, [string]$line, [string[]]$want, [int]$wait = 500, [string[]]$never = @()) {
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd $page $line"
    Check "demo-cmd $page $line" ($r -and $r.ok)
    Start-Sleep -Milliseconds $wait
    $ev = Send-Control $p "events"
    $names = @($ev.result.events | ForEach-Object { "$($_.name):$($_.value)" })
    foreach ($w in $want) { Check "  event $w" ($names -contains $w) ($names -join ",") }
    foreach ($n in $never) { Check "  no event $n" (-not ($names -contains $n)) ($names -join ",") }
}

$log = Join-Path $Scratch "shots-wp3.log"
$p = Start-Gallery @("--compare", "--page", "select", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 240000 }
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

    foreach ($s in $steps) { Shot-State $p $s[0] $s[1] $s[2] }

    # live demo commands (the main window only: the compare window has its own state)
    $null = Send-Control $p "demo select default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "select" "pick std deep" @("selected:std:deep")
    Demo-Cmd $p "select" "pick std beta" @() 400 @("selected:std:beta")   # disabled: nothing happens
    Demo-Cmd $p "select" "pick long item-30" @("selected:long:item-30")
    $null = Send-Control $p "demo menu default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "menu" "toggle" @("opened:menu") 700
    Demo-Cmd $p "menu" "activate limit" @("activated:limit", "closed:menu") 700
    $null = Send-Control $p "demo dialog default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "dialog" "open pair" @("opened:pair") 700
    Demo-Cmd $p "dialog" "accept" @("accepted:pair", "closed:pair") 500
    Demo-Cmd $p "dialog" "open danger" @("opened:danger") 700
    Demo-Cmd $p "dialog" "cancel" @("cancelled:danger", "closed:danger") 500
    $null = Send-Control $p "demo drawer default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "drawer" "open" @("opened:overlay") 700
    Demo-Cmd $p "drawer" "close" @("closed:overlay") 500
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
