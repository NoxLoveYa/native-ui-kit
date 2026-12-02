# Phase 2 done check, manual steps 1-3 of section 12 WP4, without taking the focus (see common.ps1):
#  1. the window opens with Liquid Dark; the switch to Light applies (apply time in ms, from the log);
#     one picture per theme per page.
#  2. ocean.json dropped into a --themes-dir is listed AND selected within 1 s; an edit applies live.
#  3. broken.json is listed with 3 warnings, and the diagnostics show their paths. "Reload" is timed too.
# Pictures: docs/design/phase-2-shots/gallery-<theme>-<page>.png. Output: a PASS/FAIL line per check and the numbers.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

$dir = Join-Path $Scratch "themes-check"
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dir | Out-Null
$log = Join-Path $Scratch "themes-check.log"
Remove-Item $log -ErrorAction SilentlyContinue

$p = Start-Gallery @("--themes-dir", $dir, "--log", $log, "--size", "880,700") @{ NUK_GALLERY_QUIT_MS = 60000 }
try {
    $h = Find-GalleryWindow $p
    Check "window opens" ($h -ne [IntPtr]::Zero)
    Start-Sleep -Milliseconds 1200
    $shown = Read-Log $log | Where-Object { $_.ev -eq "shown" } | Select-Object -First 1
    Check "opens with Liquid Dark on Mica" ($shown.theme -eq "builtin:liquid-dark" -and $shown.backdrop -eq "Mica") "theme=$($shown.theme) backdrop=$($shown.backdrop)"
    Check "never active, never foreground" ([G]::HasNoActivate($h) -and -not [G]::IsForeground($h)) "WS_EX_NOACTIVATE=$([G]::HasNoActivate($h))"
    Check "DWM dark attribute is 1 for Liquid Dark" ([G]::DwmInt($h, 20) -eq 1) "attr20=$([G]::DwmInt($h, 20))"

    $pages = "Themes", "Tokens", "Glass", "Shell", "Widgets"
    function Shoot-Pages([string]$theme) {
        foreach ($page in $pages) {
            [void](Invoke-Element (Find-Element $h $page))
            Start-Sleep -Milliseconds 700
            [void](Save-Shot $h ("gallery-$theme-" + $page.ToLower() + ".png"))
        }
    }
    Shoot-Pages "dark"

    # --- step 1: the switch to Light
    $t0 = Now-Ms
    [void](Invoke-Element (Find-Element $h "Liquid Light"))
    $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "builtin:liquid-light" } 3000
    Check "switch to Liquid Light applies" ($null -ne $ev) ("apply {0:N2} ms in the store, {1} ms from the click to the log line" -f $ev.ms, ($ev.t - $t0))
    Start-Sleep -Milliseconds 500
    Check "apply time <= 100 ms" ($ev.ms -le 100)
    Check "DWM dark attribute is 0 for Liquid Light" ([G]::DwmInt($h, 20) -eq 0) "attr20=$([G]::DwmInt($h, 20))"
    Shoot-Pages "light"
    $back = Now-Ms
    [void](Invoke-Element (Find-Element $h "Liquid Dark"))
    $ev2 = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "builtin:liquid-dark" -and $_.t -ge $back } 3000
    Check "switch back to Liquid Dark applies" ($null -ne $ev2) ("apply {0:N2} ms" -f $ev2.ms)
    [void](Invoke-Element (Find-Element $h "Themes"))

    # --- step 2: ocean.json
    $t0 = Now-Ms
    Copy-Item (Join-Path $Root "gallery\themes-sample\ocean.json") $dir
    $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "user:ocean" } 3000
    $ms1 = if ($ev) { $ev.t - $t0 } else { -1 }
    Check "ocean.json is listed and selected within 1 s" ($null -ne $ev -and $ms1 -le 1000) "$ms1 ms from the copy to the apply ($('{0:N2}' -f $ev.ms) ms in the store)"
    $lc = Read-Log $log | Where-Object { $_.ev -eq "list-changed" -and ($_.themes | Where-Object { $_.id -eq "user:ocean" }) } | Select-Object -First 1
    Check "ocean is in the theme list" ($null -ne $lc)
    Start-Sleep -Milliseconds 700
    # The accent bar of the selected nav item is the accent colour: read it from the window picture.
    [void](Invoke-Element (Find-Element $h "Tokens")); Start-Sleep -Milliseconds 600
    $bmp = [G]::Print($h); $px = [G]::Px($bmp, 9, 102); $bmp.Dispose()
    Check "accent is Ocean blue #3aa0ff" ([math]::Abs($px[0] - 0x3a) -le 4 -and [math]::Abs($px[1] - 0xa0) -le 4 -and [math]::Abs($px[2] - 0xff) -le 4) ("pixel rgb {0},{1},{2}" -f $px[0], $px[1], $px[2])
    foreach ($page in "Themes", "Glass") { [void](Invoke-Element (Find-Element $h $page)); Start-Sleep -Milliseconds 700; [void](Save-Shot $h ("gallery-ocean-" + $page.ToLower() + ".png")) }

    $before = (Read-Log $log | Where-Object { $_.ev -eq "applied" }).Count
    $t0 = Now-Ms
    $file = Join-Path $dir "ocean.json"
    (Get-Content $file -Raw).Replace("#3aa0ff", "#ff8a3a") | Set-Content $file -NoNewline
    $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "user:ocean" -and $_.t -ge $t0 } 3000
    $ms2 = if ($ev) { $ev.t - $t0 } else { -1 }
    Check "an edit of the accent applies live within 1 s" ($null -ne $ev -and $ms2 -le 1000) "$ms2 ms from the save to the apply ($('{0:N2}' -f $ev.ms) ms in the store)"
    Start-Sleep -Milliseconds 700
    [void](Invoke-Element (Find-Element $h "Tokens")); Start-Sleep -Milliseconds 600
    $bmp = [G]::Print($h); $px = [G]::Px($bmp, 9, 102); $bmp.Dispose()
    Check "accent is now #ff8a3a" ([math]::Abs($px[0] - 0xff) -le 4 -and [math]::Abs($px[1] - 0x8a) -le 4 -and [math]::Abs($px[2] - 0x3a) -le 4) ("pixel rgb {0},{1},{2}" -f $px[0], $px[1], $px[2])

    # --- step 3: broken.json
    $t0 = Now-Ms
    Copy-Item (Join-Path $Root "gallery\themes-sample\broken.json") $dir
    $lc = Wait-Log $log { $_.ev -eq "list-changed" -and $_.t -ge $t0 -and ($_.themes | Where-Object { $_.id -eq "user:broken" -and $_.status -eq "Warnings(3)" }) } 3000
    Check "broken.json is listed with 3 warnings" ($null -ne $lc) ("{0} ms from the copy" -f ($lc.t - $t0))
    Start-Sleep -Milliseconds 800
    [void](Invoke-Element (Find-Element $h "Themes")); Start-Sleep -Milliseconds 500
    [void](Invoke-Element (Find-Element $h "Warnings Sample, 3 warnings*")); Start-Sleep -Milliseconds 700
    $names = Dump-Names $h
    foreach ($path in "kit.acent", "kit.radius.surface", "kit.accent") {
        Check "diagnostics show $path" ([bool]($names | Where-Object { $_ -match [regex]::Escape($path) + "\s*$" }))
    }
    [void](Save-Shot $h "gallery-warnings-themes.png")

    # Reload timing (the button of the Themes page).
    $t0 = Now-Ms
    [void](Invoke-Element (Find-Element $h "Reload"))
    $ev = Wait-Log $log { $_.ev -eq "reload" -and $_.t -ge $t0 } 3000
    Check "Reload runs" ($null -ne $ev) ("{0:N2} ms in the store, {1} ms from the click to the log line" -f $ev.ms, ($ev.t - $t0))

    "---- log of this run ----"
    Read-Log $log | ForEach-Object { $_ | ConvertTo-Json -Compress -Depth 4 }
} finally {
    Stop-Gallery $p
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}
"$fail check(s) failed"
