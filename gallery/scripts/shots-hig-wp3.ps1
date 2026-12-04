# HIG redesign WP3: pictures of the overlay pages (popover, menu with the pull-down button, select, dialog, sheet, toast, tooltip), every state,
# in both themes, through the control channel. Quiet, `--compare --size 940,700`: every `shot` writes the dark main window and the light
# compare window
#   docs/design/phase-hig-shots/<page>-<state>.png and <page>-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-hig-wp3.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the live demos report their events, and run-watched.ps1 exits 0
# (no foreground, window or cursor-clip change). run-watched.ps1 builds the test-control gallery.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms): longer than motion.slow (300) for the popups (they open from a timer of 80 ms, and take a
# tick more for the focus), the alert and the sheet scale-in, and the toast rise
$steps = @(
    @("popover", "default", 500), @("popover", "open-start", 900), @("popover", "open-end", 900), @("popover", "open-flip", 900),
    @("menu", "default", 500), @("menu", "open", 900), @("menu", "open-pulldown", 900),
    @("select", "default", 500), @("select", "open", 900), @("select", "open-long", 900), @("select", "empty", 900),
    @("dialog", "default", 500), @("dialog", "open", 900), @("dialog", "open-danger", 900), @("dialog", "open-three", 900), @("dialog", "open-busy", 900),
    @("sheet", "default", 500), @("sheet", "open", 900), @("sheet", "open-tall", 900), @("sheet", "open-busy", 900),
    @("toast", "default", 500), @("toast", "toast", 900), @("toast", "toast-undo", 900), @("toast", "toast-long", 900),
    @("tooltip", "default", 500), @("tooltip", "shown", 900), @("tooltip", "shown-long", 900), @("tooltip", "shown-above", 900)
)

# the events a state must report (page/state -> name, value)
$expect = @{
    "popover/open-start"   = @("opened", "start")
    "popover/open-end"     = @("opened", "end")
    "popover/open-flip"    = @("opened", "flip")
    "menu/open"            = @("opened", "menu")
    "menu/open-pulldown"   = @("opened", "pulldown")
    "select/open"          = @("opened", "std")
    "select/open-long"     = @("opened", "long")
    "select/empty"         = @("opened", "empty")
    "dialog/open"          = @("opened", "pair")
    "dialog/open-danger"   = @("opened", "danger")
    "dialog/open-three"    = @("opened", "three")
    "dialog/open-busy"     = @("opened", "busy")
    "sheet/open"           = @("opened", "short")
    "sheet/open-tall"      = @("opened", "tall")
    "sheet/open-busy"      = @("opened", "busy")
    "toast/toast"          = @("shown", "toast")
    "toast/toast-undo"     = @("shown", "toast-undo")
    "toast/toast-long"     = @("shown", "toast-long")
    "tooltip/shown"        = @("shown", "Rescan audio devices")
    "tooltip/shown-above"  = @("shown", "Flips above the button: no room below")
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
    $r = Send-Control $p "shot $(Join-Path $ShotsHig $name)" 30000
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

$log = Join-Path $Scratch "shots-hig-wp3.log"
$p = Start-Gallery @("--compare", "--page", "popover", "--size", "940,700") $log @{ NUK_GALLERY_QUIT_MS = 300000 }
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

    # A page that is left while it has a popup, a dialog or a sheet open never reports the close, so KitTooltip.popups would stay up and no
    # tooltip would show again (a Slint popup has no destructor hook): each page is put back to `default` before the next one starts.
    $prev = $null
    foreach ($s in $steps) {
        if ($prev -and $prev -ne $s[0]) {
            $null = Send-Control $p "demo $prev default"
            Start-Sleep -Milliseconds 400
        }
        Shot-State $p $s[0] $s[1] $s[2]
        $prev = $s[0]
    }
    $null = Send-Control $p "demo $prev default"

    # live demo commands (the main window only: the compare window has its own state)
    $null = Send-Control $p "demo popover default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "popover" "toggle start" @("opened:start") 700
    Demo-Cmd $p "popover" "toggle start" @("closed:start") 500

    $null = Send-Control $p "demo menu default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "menu" "toggle" @("opened:menu") 700
    Demo-Cmd $p "menu" "activate limit" @("activated:limit", "closed:menu") 700
    Demo-Cmd $p "menu" "pulldown toggle" @("opened:pulldown") 700
    Demo-Cmd $p "menu" "pulldown activate snap" @("activated:pulldown:snap", "closed:pulldown") 700
    Demo-Cmd $p "menu" "pulldown toggle" @("opened:pulldown") 700
    Demo-Cmd $p "menu" "pulldown activate nope" @() 400 @("activated:pulldown:nope")      # unknown id: nothing happens
    Demo-Cmd $p "menu" "pulldown toggle" @("closed:pulldown") 500

    $null = Send-Control $p "demo select default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "select" "pick std deep" @("selected:std:deep")
    Demo-Cmd $p "select" "pick std beta" @() 400 @("selected:std:beta")   # disabled: nothing happens
    Demo-Cmd $p "select" "pick long item-30" @("selected:long:item-30")

    $null = Send-Control $p "demo dialog default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "dialog" "open pair" @("opened:pair") 700
    Demo-Cmd $p "dialog" "accept" @("accepted:pair", "closed:pair") 500
    Demo-Cmd $p "dialog" "open danger" @("opened:danger") 700
    Demo-Cmd $p "dialog" "cancel" @("cancelled:danger", "closed:danger") 500
    Demo-Cmd $p "dialog" "open three" @("opened:three") 700
    Demo-Cmd $p "dialog" "cancel" @("cancelled:three", "closed:three") 500

    $null = Send-Control $p "demo sheet default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "sheet" "open short" @("opened:short") 700
    Demo-Cmd $p "sheet" "done" @("done:short", "closed:short") 500 @("cancelled:short")
    Demo-Cmd $p "sheet" "open tall" @("opened:tall") 700
    Demo-Cmd $p "sheet" "cancel" @("cancelled:tall", "closed:tall") 500

    $null = Send-Control $p "demo toast default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "toast" "show-undo Removed Denoise" @("shown:Removed Denoise") 500
    Demo-Cmd $p "toast" "undo" @("undone:Removed Denoise") 400
    Demo-Cmd $p "toast" "dismiss" @() 300

    $null = Send-Control $p "demo tooltip default"
    Start-Sleep -Milliseconds 500
    Demo-Cmd $p "tooltip" "show icon" @("shown:Reset every filter to its default value, then play the sound again from the start") 700
    Demo-Cmd $p "tooltip" "hide" @("hidden:Reset every filter to its default value, then play the sound again from the start") 500
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
