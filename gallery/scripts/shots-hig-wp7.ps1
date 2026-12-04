# HIG redesign WP7 (integration): pictures of the two pattern pages, the Typical screen and Settings (the mockup's screens built from
# kit widgets), in both themes, wide (1100 x 760), at the default 940 x 700, short (940 x 420: the pages overflow, so the scroll edge
# shows) and narrow (560 x 640, the window's minimum: the in-page sidebar and the gallery's sidebar hidden), through the control channel. Quiet, `--compare`: every `shot` writes the dark main
# window and the light compare window
#   docs/design/phase-hig-shots/<page>-<state>.png and <page>-<state>-compare.png
# and checks the live demos (pane choice, filters, the remove confirm, the pop-ups) by their events.
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-hig-wp7.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the demo events arrive, and run-watched.ps1 exits 0 (no
# foreground, window or cursor-clip change). Build first:  cargo kit-gui
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms), file name (without .png). The popups open from an 80 ms timer and fade in over
# motion.fast; the waits leave every picture at rest.
$steps = @(
    @("typical", "calm", 900, "typical-calm"),
    @("typical", "default", 1100, "typical-default"),
    @("typical", "menu", 1000, "typical-menu"),
    @("typical", "select", 1000, "typical-select"),
    @("typical", "dialog", 1000, "typical-dialog"),
    @("typical", "devices", 800, "typical-devices"),
    @("typical", "settings", 800, "typical-settings"),
    @("settings", "default", 900, "settings-default"),
    @("settings", "general", 800, "settings-general"),
    @("settings", "select", 1100, "settings-select"),
    @("settings", "home", 800, "settings-home")
)
function Events($p) { @((Send-Control $p "events").result.events) }
function Has($events, [string]$page, [string]$name, [string]$value) {
    @($events | Where-Object { $_.page -eq $page -and $_.name -eq $name -and $_.value -eq $value }).Count -ge 1
}
function ShotPair($p, [string]$name) {
    $r = Send-Control $p "shot $(Join-Path $ShotsHig "$name.png")" 30000
    Check "shot $name.png" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
    foreach ($f in @($r.result.files)) {
        $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
        Check "picture $(Split-Path -Leaf $f.path) > 10 KB" ($len -gt 10240) "$len bytes"
    }
}
function Open-Gallery([string]$page, [string]$size, [string]$logName, [int]$quitMs = 240000) {
    # `$script:p`, not a return value: the Check lines of this function are output too, and would end up in the caller's variable.
    $script:p = Start-Gallery @("--compare", "--page", $page, "--size", $size) (Join-Path $Scratch $logName) @{ NUK_GALLERY_QUIT_MS = $quitMs }
    $h = Wait-MainWindow $p
    Check "$logName main window opens" ($h -ne [IntPtr]::Zero)
    $two = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 8000 -and -not $two) {
        $r = Send-Control $p "ping"
        if (@($r.result.windows).Count -eq 2) { $two = $r.result } else { Start-Sleep -Milliseconds 100 }
    }
    Check "$logName two windows (dark main, light compare)" ($null -ne $two) "scale=$($two.scale)"
    Start-Sleep -Milliseconds 800
}

# ---- 1. 940 x 700: every state of both pages, and the live demos --------------------------------------------------------------
Open-Gallery "typical" "940,700" "shots-hig-wp7.log"
try {
    foreach ($s in $steps) {
        $page, $state, $wait, $name = $s
        $r = Send-Control $p "demo $page $state"
        Check "demo $page $state" ($r -and $r.ok -and $r.result.state -eq $state)
        Start-Sleep -Milliseconds $wait
        ShotPair $p $name
    }

    # Typical: the events of the states, the chain, the panes.
    $null = Send-Control $p "demo typical calm"
    Start-Sleep -Milliseconds 700
    $null = Send-Control $p "events clear"
    $null = Send-Control $p "demo typical menu"
    Start-Sleep -Milliseconds 700
    Check "typical menu state opened the Add Filter menu" (Has (Events $p) "typical" "opened" "add-filter")
    $null = Send-Control $p "demo typical dialog"
    Start-Sleep -Milliseconds 700
    Check "typical dialog state opened the remove confirm" (Has (Events $p) "typical" "opened" "remove-dialog")
    $null = Send-Control $p "demo typical calm"
    Start-Sleep -Milliseconds 500
    $null = Send-Control $p "events clear"
    foreach ($pane in "devices", "log", "settings", "chain") {
        $r = Send-Control $p "demo-cmd typical pane $pane"
        Check "typical pane $pane answers" ($r -and $r.ok -and $r.result.pane -eq $pane)
        Start-Sleep -Milliseconds 250
    }
    Check "typical reports pane:devices .. pane:chain" ((Has (Events $p) "typical" "pane" "devices") -and (Has (Events $p) "typical" "pane" "chain"))
    $r = Send-Control $p "demo-cmd typical pane nope"
    Check "typical refuses an unknown pane" ($r -and -not $r.ok) "$($r.error)"
    $r = Send-Control $p "demo-cmd typical settings"
    Check "typical no longer has the v1 'settings' popover command" ($r -and -not $r.ok) "$($r.error)"

    # Settings: the pane and page commands, reported.
    $null = Send-Control $p "demo settings default"
    Start-Sleep -Milliseconds 800
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd settings pane general"
    Check "settings pane general answers" ($r -and $r.ok)
    Start-Sleep -Milliseconds 300
    $r = Send-Control $p "demo-cmd settings pane appearance"
    Check "settings pane appearance answers" ($r -and $r.ok)
    Start-Sleep -Milliseconds 300
    $r = Send-Control $p "demo-cmd settings page home"
    Check "settings page home answers" ($r -and $r.ok)
    Start-Sleep -Milliseconds 300
    $r = Send-Control $p "demo-cmd settings page settings"
    Start-Sleep -Milliseconds 300
    $ev = Events $p
    Check "settings reports pane:general, pane:appearance, page:home, page:settings" ((Has $ev "settings" "pane" "general") -and (Has $ev "settings" "pane" "appearance") -and (Has $ev "settings" "page" "home") -and (Has $ev "settings" "page" "settings")) (($ev | Where-Object { $_.page -eq "settings" } | ForEach-Object { "$($_.name):$($_.value)" }) -join ",")
    $r = Send-Control $p "demo-cmd settings pane about"
    Check "settings refuses a pane it does not have" ($r -and -not $r.ok) "$($r.error)"
} finally {
    Stop-Gallery $p
}

# ---- 2. wide, 1100 x 760 -------------------------------------------------------------------------------------------------------
Open-Gallery "typical" "1100,760" "shots-hig-wp7-wide.log" 120000
try {
    foreach ($s in @(@("typical", "default", 1100, "typical-default-wide"), @("typical", "calm", 900, "typical-calm-wide"), @("settings", "default", 900, "settings-default-wide"), @("settings", "general", 800, "settings-general-wide"))) {
        $page, $state, $wait, $name = $s
        $null = Send-Control $p "demo $page $state"
        Start-Sleep -Milliseconds $wait
        ShotPair $p $name
    }
} finally {
    Stop-Gallery $p
}

# ---- 3. short, 940 x 420: the Settings page overflows, so the scroll edge shows ------------------------------------------------
Open-Gallery "settings" "940,420" "shots-hig-wp7-short.log" 120000
try {
    foreach ($s in @(@("settings", "scrolled", 1000, "settings-scrolled"), @("typical", "default", 1100, "typical-short"))) {
        $page, $state, $wait, $name = $s
        $null = Send-Control $p "demo $page $state"
        Start-Sleep -Milliseconds $wait
        ShotPair $p $name
    }
} finally {
    Stop-Gallery $p
}

# ---- 4. narrow, 560 x 640: the window's minimum is 500; the sidebars hide -------------------------------------------------------
Open-Gallery "typical" "560,640" "shots-hig-wp7-narrow.log" 120000
try {
    foreach ($s in @(@("typical", "calm", 900, "typical-narrow"), @("typical", "menu", 1000, "typical-menu-narrow"), @("settings", "default", 900, "settings-narrow"), @("settings", "general", 800, "settings-general-narrow"))) {
        $page, $state, $wait, $name = $s
        $null = Send-Control $p "demo $page $state"
        Start-Sleep -Milliseconds $wait
        ShotPair $p $name
    }
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
