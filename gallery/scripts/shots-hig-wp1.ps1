# HIG redesign WP1: pictures of the foundation pages (tokens, type at 100 / 150 / 200 % text size, glass, icons, button, form, and the
# page list with its sections), in both themes, through the control channel. Quiet, `--compare --size 880,700`: every `shot` writes the
# dark main window and the light compare window
#   docs/design/phase-hig-shots/<page>-<state>.png and <page>-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-hig-wp1.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the live demos report, and run-watched.ps1 exits 0 (no
# foreground, window or cursor-clip change). Build first:  cargo kit-gui
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms), file name (without .png)
$steps = @(
    @("tokens", "default", 600, "tokens-default"),
    @("type", "default", 600, "type-default"),
    @("glass", "default", 700, "glass-default"),
    @("icon", "default", 600, "icon-default"),
    @("button", "default", 600, "button-default"),
    @("form", "default", 600, "form-default"),
    @("form", "scrolled", 800, "form-scrolled"),
    @("checkbox", "default", 400, "checkbox-default"),
    @("themes", "default", 600, "themes-default")
)

$log = Join-Path $Scratch "shots-hig-wp1.log"
$p = Start-Gallery @("--compare", "--page", "tokens", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 180000 }
function ShotPair([string]$name) {
    $r = Send-Control $p "shot $(Join-Path $ShotsHig "$name.png")"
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
    }

    # The Type page at the system text size 100 (done above), 150 and 200 %: content text grows, the page list and the row labels do not.
    $null = Send-Control $p "demo type default"
    Start-Sleep -Milliseconds 500
    foreach ($percent in 150, 200) {
        $r = Send-Control $p "demo-cmd type scale $percent"
        Check "type scale $percent" ($r -and $r.ok -and $r.result.text_scale_percent -eq $percent) ("font.scale " + $r.result.font_scale)
        Start-Sleep -Milliseconds 700
        ShotPair "type-scale-$percent"
    }
    $r = Send-Control $p "demo-cmd type scale 100"
    Check "type scale back to 100" ($r -and $r.ok -and $r.result.font_scale -eq 1)

    # The live link row of the Form page reports.
    $null = Send-Control $p "demo form default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $null = Send-Control $p "demo-cmd form click"
    Start-Sleep -Milliseconds 200
    $ev = Send-Control $p "events"
    $names = @($ev.result.events | ForEach-Object { "$($_.name):$($_.value)" })
    Check "form demo-cmd click reports activated:link" ($names -contains "activated:link") ($names -join ",")

    # A page refuses a command it does not have, and says so (the Checkbox page has no `click`).
    $r = Send-Control $p "demo-cmd checkbox click"
    Check "a page refuses a command it does not have" ($r -and -not $r.ok) "$($r.error)"
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
