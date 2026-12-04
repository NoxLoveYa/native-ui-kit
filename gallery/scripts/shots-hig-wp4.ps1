# HIG redesign WP4 (structure): pictures of the TitleBar v2, Sidebar, Tabs, Drawer (inspector), Card, Banner and ReorderList pages, and of
# the gallery window itself (which is the structure: the unified bar over the kit Sidebar), in both themes, through the control channel.
# Quiet, `--compare --size 940,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-hig-shots/<page>-<state>.png and <page>-<state>-compare.png
# A second run at 640 px wide shows the narrow window (the sidebar hidden below 760 px, the toggle in the toolbar).
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-hig-wp4.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the demo events arrive, and run-watched.ps1 exits 0 (no
# foreground, window or cursor-clip change). Build first:  cargo build -p nuk-gallery --features test-control
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms), file name (without .png). The waits are longer than motion.slow (300 ms) plus the
# sidebar's spring, so every picture is of a state at rest.
$steps = @(
    @("title-bar", "default", 900, "title-bar-default"),
    @("title-bar", "settings-open", 800, "title-bar-settings-open"),
    @("title-bar", "no-sidebar", 1000, "title-bar-no-sidebar"),
    @("sidebar", "default", 800, "sidebar-default"),
    @("sidebar", "collapsed", 1000, "sidebar-collapsed"),
    @("sidebar", "overlay", 1000, "sidebar-overlay"),
    @("tabs", "default", 700, "tabs-default"),
    @("tabs", "second", 700, "tabs-second"),
    @("drawer", "default", 500, "drawer-default"),
    @("drawer", "docked", 800, "drawer-docked"),
    @("drawer", "overlay", 1000, "drawer-overlay"),
    @("card", "default", 600, "card-default"),
    @("card", "skins", 800, "card-skins"),
    @("banner", "default", 800, "banner-default"),
    @("reorder-list", "default", 600, "reorder-list-default"),
    @("reorder-list", "lifted", 900, "reorder-list-lifted"),
    @("reorder-list", "dragging", 900, "reorder-list-dragging")
)

function Events($p) { @((Send-Control $p "events").result.events) }
function Has($events, [string]$page, [string]$name, [string]$value) {
    @($events | Where-Object { $_.page -eq $page -and $_.name -eq $name -and $_.value -eq $value }).Count -ge 1
}

$log = Join-Path $Scratch "shots-hig-wp4.log"
$p = Start-Gallery @("--compare", "--page", "title-bar", "--size", "940,700") $log @{ NUK_GALLERY_QUIT_MS = 240000 }
function ShotPair([string]$name) {
    $r = Send-Control $p "shot $(Join-Path $ShotsHig "$name.png")" 30000
    Check "shot $name.png" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
    foreach ($f in @($r.result.files)) {
        $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
        Check "picture $(Split-Path -Leaf $f.path) > 10 KB" ($len -gt 10240) "$len bytes"
    }
}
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
        $page, $state, $wait, $name = $s
        $r = Send-Control $p "demo $page $state"
        Check "demo $page $state" ($r -and $r.ok -and $r.result.state -eq $state)
        Start-Sleep -Milliseconds $wait
        ShotPair $name
        if ($page -eq "drawer") {
            # close it before the next page: its close button took the focus, and its tooltip bubble would stay on the next picture
            $null = Send-Control $p "demo-cmd drawer close"
            Start-Sleep -Milliseconds 400
        }
    }

    # The Sidebar page: a row is chosen from code; the demo reports it; the sidebar collapses and opens again.
    $null = Send-Control $p "demo sidebar default"
    Start-Sleep -Milliseconds 500
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd sidebar select devices"
    Check "sidebar select devices answers" ($r -and $r.ok)
    Start-Sleep -Milliseconds 300
    Check "sidebar reports selected:devices" (Has (Events $p) "sidebar" "selected" "devices")
    ShotPair "sidebar-selected"
    $r = Send-Control $p "demo-cmd sidebar menu"
    Check "sidebar menu (overlay) answers" ($r -and $r.ok)
    Start-Sleep -Milliseconds 900
    $r = Send-Control $p "demo-cmd sidebar menu-close"
    Check "sidebar menu-close answers" ($r -and $r.ok)
    $r = Send-Control $p "demo-cmd sidebar bogus"
    Check "sidebar refuses an unknown command" ($r -and -not $r.ok) "$($r.error)"

    # The TitleBar page: the sidebar header collapses (the toolbar moves to the left edge) and opens again.
    $null = Send-Control $p "demo title-bar default"
    Start-Sleep -Milliseconds 500
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd title-bar sidebar"
    Check "title-bar sidebar toggle answers" ($r -and $r.ok)
    Start-Sleep -Milliseconds 1000
    Check "title-bar reports clicked:toggle-sidebar" (Has (Events $p) "title-bar" "clicked" "toggle-sidebar")
    ShotPair "title-bar-header-closed"
    $null = Send-Control $p "demo-cmd title-bar sidebar"
    Start-Sleep -Milliseconds 800

    # Tabs: a tab is chosen from code and reported.
    $null = Send-Control $p "demo tabs default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd tabs select firmware"
    Check "tabs select firmware answers" ($r -and $r.ok)
    Start-Sleep -Milliseconds 400
    Check "tabs reports changed:firmware" (Has (Events $p) "tabs" "changed" "firmware")
    ShotPair "tabs-firmware"

    # Card: the fold, through the card's own toggle(); the disclosure chevron turns.
    $null = Send-Control $p "demo card default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $null = Send-Control $p "demo-cmd card toggle denoise"
    $null = Send-Control $p "demo-cmd card toggle denoise"
    $null = Send-Control $p "demo-cmd card collapse-all"
    Start-Sleep -Milliseconds 500
    $ev = Events $p
    Check "card toggled: folded then open" ((Has $ev "card" "toggled" "denoise:folded") -and (Has $ev "card" "toggled" "denoise:open"))
    Check "card collapse-all reported" (Has $ev "card" "collapse-all" "")
    ShotPair "card-collapsed"
    $null = Send-Control $p "demo-cmd card expand-all"

    # Banner: the buttons, through the banner's own trigger-action() and dismiss()
    $null = Send-Control $p "demo banner default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    foreach ($c in @("action info", "action warn", "action error", "dismiss info", "dismiss error")) { $null = Send-Control $p "demo-cmd banner $c" }
    Start-Sleep -Milliseconds 300
    $ev = Events $p
    Check "banner actions reported" ((Has $ev "banner" "action" "info") -and (Has $ev "banner" "action" "warn") -and (Has $ev "banner" "action" "error"))
    Check "banner dismissals reported" ((Has $ev "banner" "dismissed" "info") -and (Has $ev "banner" "dismissed" "error"))
    $null = Send-Control $p "demo-cmd banner reset"

    # Drawer: the inspector opens and closes from code.
    $null = Send-Control $p "demo drawer default"
    Start-Sleep -Milliseconds 500
    $null = Send-Control $p "events clear"
    $null = Send-Control $p "demo-cmd drawer open"
    Start-Sleep -Milliseconds 700
    $null = Send-Control $p "demo-cmd drawer close"
    Start-Sleep -Milliseconds 300
    $ev = @(Events $p)
    Check "drawer reported opened and closed" (@($ev | Where-Object { $_.page -eq "drawer" -and $_.name -eq "opened" }).Count -ge 1 -and @($ev | Where-Object { $_.page -eq "drawer" -and $_.name -eq "closed" }).Count -ge 1)
} finally {
    Stop-Gallery $p
}

# The narrow window: below 760 px the sidebar hides and the toolbar keeps the toggle and the page title.
$log2 = Join-Path $Scratch "shots-hig-wp4-narrow.log"
$p = Start-Gallery @("--compare", "--page", "card", "--size", "640,640") $log2 @{ NUK_GALLERY_QUIT_MS = 60000 }
try {
    $h = Wait-MainWindow $p
    Check "narrow: main window opens" ($h -ne [IntPtr]::Zero)
    Start-Sleep -Milliseconds 1500
    $r = Send-Control $p "demo card default"
    Check "narrow: demo card default" ($r -and $r.ok)
    Start-Sleep -Milliseconds 900
    ShotPair "gallery-narrow-card"
    $r = Send-Control $p "demo tabs default"
    Start-Sleep -Milliseconds 900
    ShotPair "gallery-narrow-tabs"
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
