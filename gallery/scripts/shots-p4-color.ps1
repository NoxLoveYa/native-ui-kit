# Phase 4 WP2: the ColorField page. Pictures of its demo states (default, open, open-alpha, bad-hex) in both themes, through
# the control channel, and the live demo commands (typed hex through the real parse, `committed` events).
# Quiet, `--compare --size 880,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-4-shots/color-field-<state>.png and color-field-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-p4-color.ps1
# Pass = every command answers ok, every picture is larger than 10 KB and written by this run, the open states report
# `opened`, the demo commands report their events, "0 check(s) failed", and run-watched.ps1 exits 0 (no foreground, window
# or cursor-clip change). run-watched.ps1 builds the test-control gallery.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }
$Shots4 = if ($env:NUK_SHOTS_DIR) { $env:NUK_SHOTS_DIR } else { Join-Path $Root "docs\design\phase-4-shots" }
New-Item -ItemType Directory -Force $Shots4 | Out-Null
$started = Get-Date

# state, wait after the state change (ms): the panel opens from a timer (80 ms), fades in over motion.fast, takes the focus
$steps = @(@("default", 500), @("open", 900), @("open-alpha", 900), @("bad-hex", 1000))
# the events a state must report (state -> name, value)
$expect = @{ "open" = @("opened", "plain"); "open-alpha" = @("opened", "alpha"); "bad-hex" = @("opened", "plain") }

function Shot-State($p, [string]$state, [int]$wait) {
    $null = Send-Control $p "demo color-field default"      # a state that opens something starts from the closed page
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo color-field $state"
    Check "demo color-field $state" ($r -and $r.ok -and $r.result.state -eq $state)
    Start-Sleep -Milliseconds $wait
    $name = "color-field-$state.png"
    $r = Send-Control $p "shot $(Join-Path $Shots4 $name)" 30000
    Check "shot $name" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
    foreach ($f in @($r.result.files)) {
        $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
        Check "picture $(Split-Path -Leaf $f.path) > 10 KB, written by this run" ($len -gt 10240 -and (Get-Item $f.path).LastWriteTime -ge $started) "$len bytes"
    }
    if ($expect.ContainsKey($state)) {
        $ev = Send-Control $p "events"
        $want = $expect[$state]
        $hit = @($ev.result.events | Where-Object { $_.page -eq "color-field" -and $_.name -eq $want[0] -and $_.value -eq $want[1] })
        Check "$state reported $($want[0]):$($want[1])" ($hit.Count -ge 1) "events=$(@($ev.result.events | ForEach-Object { "$($_.name):$($_.value)" }) -join ',')"
    }
}

# a live demo command, then the events it must cause (and not cause), names as "name:value"
function Demo-Cmd($p, [string]$line, [string[]]$want, [int]$wait = 500, [string[]]$never = @()) {
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd color-field $line"
    Check "demo-cmd color-field $line" ($r -and $r.ok)
    Start-Sleep -Milliseconds $wait
    $ev = Send-Control $p "events"
    $names = @($ev.result.events | ForEach-Object { "$($_.name):$($_.value)" })
    foreach ($w in $want) { Check "  event $w" ($names -contains $w) ($names -join ",") }
    foreach ($n in $never) { Check "  no event $n" (-not ($names -contains $n)) ($names -join ",") }
}

$log = Join-Path $Scratch "shots-p4-color.log"
$p = Start-Gallery @("--compare", "--page", "color-field", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 240000 }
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

    foreach ($s in $steps) { Shot-State $p $s[0] $s[1] }

    # live demo commands (the main window only): typed hex goes through KitColorText.parse (nuk::color_glue!) and Enter
    $null = Send-Control $p "demo color-field default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "set #ff8800" @("committed:#ff8800") 600
    $r = Send-Control $p "demo-cmd color-field value"
    Check "value after set: plain #ff8800" ($r -and $r.ok -and $r.result.plain -eq "#ff8800") "$($r.result.plain)"
    Demo-Cmd $p "set ff0" @("committed:#ffff00") 600                                  # a short form, no #
    Demo-Cmd $p "set zz" @() 500 @("committed:#ffff00", "committed:zz")              # refused: nothing is committed
    $r = Send-Control $p "demo-cmd color-field value"
    Check "value after a refused text: still #ffff00" ($r -and $r.ok -and $r.result.plain -eq "#ffff00") "$($r.result.plain)"
    Demo-Cmd $p "set-alpha #11223380" @("committed:alpha:#11223380") 600
    $r = Send-Control $p "demo-cmd color-field value"
    Check "value after set-alpha: #11223380" ($r -and $r.ok -and $r.result.alpha -eq "#11223380") "$($r.result.alpha)"
    Demo-Cmd $p "set #123456ff" @() 500 @("committed:#123456")                        # the RGB field has no alpha forms
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
