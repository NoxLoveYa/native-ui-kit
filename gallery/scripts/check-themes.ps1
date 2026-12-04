# Phase 2 done check, manual steps 1-3 of section 12 WP4, through the `--control stdin` channel (see common.ps1):
#  1. the window opens with Liquid Dark; the switch to Light applies (apply time in ms, from the log);
#     one picture per theme per page.
#  2. ocean.json dropped into a --themes-dir is listed AND selected within 1 s; an edit applies live.
#  3. broken.json is listed with 3 warnings, and `diag` lists exactly the three paths of the file. "Reload" is timed too.
# Pictures: docs/design/phase-2-shots/gallery-<theme>-<page>.png. Output: a PASS/FAIL line per check and the numbers.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }
function Near($px, [int]$r, [int]$g, [int]$b) { [math]::Abs($px.r - $r) -le 4 -and [math]::Abs($px.g - $g) -le 4 -and [math]::Abs($px.b - $b) -le 4 }

$dir = Join-Path $Scratch "themes-check"
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dir | Out-Null
$log = Join-Path $Scratch "themes-check.log"

$p = Start-Gallery @("--themes-dir", $dir, "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 90000 }
try {
    $h = Wait-MainWindow $p
    Check "window opens" ($h -ne [IntPtr]::Zero)
    Start-Sleep -Milliseconds 1200
    $shown = Read-Log | Where-Object { $_.ev -eq "shown" } | Select-Object -First 1
    Check "opens with Liquid Dark on Mica" ($shown.theme -eq "builtin:liquid-dark" -and $shown.backdrop -eq "Mica") "theme=$($shown.theme) backdrop=$($shown.backdrop)"
    Check "never active, never foreground" ([W]::HasNoActivate($h) -and -not [W]::IsForeground($h)) "WS_EX_NOACTIVATE=$([W]::HasNoActivate($h))"
    Check "DWM dark attribute is 1 for Liquid Dark" ([W]::DwmInt($h, 20) -eq 1) "attr20=$([W]::DwmInt($h, 20))"

    $pages = "themes", "tokens", "glass", "shell", "widgets"
    function Shoot-Pages([string]$theme) {
        foreach ($page in $pages) {
            [void](Send-Control $p "page $page")
            Start-Sleep -Milliseconds 500
            [void](Save-Shot $p "gallery-$theme-$page.png")
        }
    }
    Shoot-Pages "dark"

    # --- step 1: the switch to Light
    $t0 = Now-Ms
    $r = Send-Control $p "theme builtin:liquid-light"
    $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "builtin:liquid-light" } 3000
    Check "switch to Liquid Light applies" ($null -ne $ev -and $r.ok) ("apply {0:N2} ms in the store, {1} ms from the command to the log line" -f $ev.ms, ($r.t - $t0))
    Start-Sleep -Milliseconds 500
    Check "apply time <= 100 ms" ($null -ne $ev -and $ev.ms -le 100)
    Check "DWM dark attribute is 0 for Liquid Light" ([W]::DwmInt($h, 20) -eq 0) "attr20=$([W]::DwmInt($h, 20))"
    Shoot-Pages "light"
    $back = Now-Ms
    [void](Send-Control $p "theme builtin:liquid-dark")
    $ev2 = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "builtin:liquid-dark" -and $_.t -ge $back } 3000
    Check "switch back to Liquid Dark applies" ($null -ne $ev2) ("apply {0:N2} ms" -f $ev2.ms)
    [void](Send-Control $p "page themes")

    # --- step 2: ocean.json
    $t0 = Now-Ms
    Copy-Item (Join-Path $Root "gallery\themes-sample\ocean.json") $dir
    $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "user:ocean" } 3000
    $ms1 = if ($ev) { $ev.t - $t0 } else { -1 }
    Check "ocean.json is listed and selected within 1 s" ($null -ne $ev -and $ms1 -le 1000) "$ms1 ms from the copy to the apply ($('{0:N2}' -f $ev.ms) ms in the store)"
    $lc = Read-Log | Where-Object { $_.ev -eq "list-changed" -and ($_.themes | Where-Object { $_.id -eq "user:ocean" }) } | Select-Object -First 1
    Check "ocean is in the theme list" ($null -ne $lc)
    $r = Send-Control $p "list"
    $oc = $r.result.themes | Where-Object { $_.id -eq "user:ocean" }
    Check "list: ocean is selected" ($oc.selected -eq $true -and $r.result.selected -eq "user:ocean") "status=$($oc.status) origin=$($oc.origin)"
    Start-Sleep -Milliseconds 700
    # The accent chip of the tokens page is the accent colour: read its centre from the window. The page reports the chip's rectangle
    # (`geom token-accent`, physical pixels), so the pixel follows the layout (a sidebar, a window of any width) instead of a
    # hard-coded position.
    function Accent-Pixel {
        [void](Send-Control $p "page tokens"); Start-Sleep -Milliseconds 600
        $g = Send-Control $p "geom token-accent"
        if (-not ($g -and $g.ok)) { return $null }
        $cx = [int][math]::Round($g.result.x + $g.result.w / 2); $cy = [int][math]::Round($g.result.y + $g.result.h / 2)
        return (Send-Control $p "pixel $cx $cy")
    }
    $r = Accent-Pixel
    Check "accent is Ocean blue #3aa0ff" ($r -and $r.ok -and (Near $r.result 0x3a 0xa0 0xff)) "pixel $($r.result.hex)"
    foreach ($page in "themes", "glass") { [void](Send-Control $p "page $page"); Start-Sleep -Milliseconds 700; [void](Save-Shot $p "gallery-ocean-$page.png") }

    $t0 = Now-Ms
    $file = Join-Path $dir "ocean.json"
    (Get-Content $file -Raw).Replace("#3aa0ff", "#ff8a3a") | Set-Content $file -NoNewline
    $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "user:ocean" -and $_.t -ge $t0 } 3000
    $ms2 = if ($ev) { $ev.t - $t0 } else { -1 }
    Check "an edit of the accent applies live within 1 s" ($null -ne $ev -and $ms2 -le 1000) "$ms2 ms from the save to the apply ($('{0:N2}' -f $ev.ms) ms in the store)"
    Start-Sleep -Milliseconds 700
    $r = Accent-Pixel
    Check "accent is now #ff8a3a" ($r -and $r.ok -and (Near $r.result 0xff 0x8a 0x3a)) "pixel $($r.result.hex)"

    # --- step 3: broken.json
    $t0 = Now-Ms
    Copy-Item (Join-Path $Root "gallery\themes-sample\broken.json") $dir
    $lc = Wait-Log $log { $_.ev -eq "list-changed" -and $_.t -ge $t0 -and ($_.themes | Where-Object { $_.id -eq "user:broken" -and $_.status -eq "Warnings(3)" }) } 3000
    Check "broken.json is listed with 3 warnings" ($null -ne $lc) ("{0} ms from the copy" -f ($lc.t - $t0))
    Start-Sleep -Milliseconds 800
    $r = Send-Control $p "diag user:broken"
    $paths = @($r.result.diagnostics | ForEach-Object { $_.path })
    foreach ($path in "kit.acent", "kit.radius.surface", "kit.accent") {
        Check "diag has $path" ($paths -contains $path)
    }
    Check "diag has exactly 3 warnings" ($paths.Count -eq 3 -and @($r.result.diagnostics | Where-Object { $_.severity -eq "warning" }).Count -eq 3) ("paths: " + ($paths -join ", "))
    "  diag: " + (($r.result.diagnostics | ForEach-Object { "$($_.severity) $($_.path): $($_.message)" }) -join " | ")
    [void](Send-Control $p "page themes")
    $r = Send-Control $p "inspect user:broken"; Start-Sleep -Milliseconds 700
    foreach ($path in "kit.acent", "kit.radius.surface", "kit.accent") {
        Check "the Themes page lists $path" ($r.ok -and $r.result.shown_paths -contains $path)
    }
    [void](Save-Shot $p "gallery-warnings-themes.png")

    # Reload timing (the button of the Themes page).
    $t0 = Now-Ms
    $r = Send-Control $p "reload"
    Check "Reload runs" ($r.ok -and $r.result.ms -ge 0) ("{0:N2} ms in the store, {1} ms from the command to the log line" -f $r.result.ms, ($r.t - $t0))

    "---- log of this run ----"
    Read-Log | ForEach-Object { $_ | ConvertTo-Json -Compress -Depth 6 }
} finally {
    Stop-Gallery $p
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}
"$fail check(s) failed"
