# Phase 4 acceptance (WP4): the final themes, the ColorField, the theme editor, and the Phase 3 regression with the new
# colours.
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-phase4.ps1
# run-watched.ps1 builds the test-control gallery and watches the foreground; this script
#   1. runs shots-p4-themes.ps1 (WP1: every Phase 3 page state again in both themes, the page pixel against bg over the Mica
#      fallback, the lite hairline), shots-p4-color.ps1 (WP2: the ColorField states and the typed-hex commands) and
#      shots-p4-editor.ps1 (WP4: the editor states, the window material cycle Off, Acrylic, Mica, Mica Alt, the save flow
#      with no echo apply and no flicker event, undo and redo, duplicate, rename, delete on scratch files, the external
#      edit, the bench: release p95 <= 4 ms),
#   2. runs check-phase3.ps1 (the regression: shots-wp1..5, the typical page, the perf budget p95(full) - p95(off) <= 1 ms
#      on a release build),
#   3. checks that every expected Phase 4 picture exists in both themes (<name>.png and <name>-compare.png), is above 10 KB
#      and was written by this run,
#   4. prints "N check(s) failed" and throws when N > 0.
# The foreground watcher of run-watched.ps1 decides the other half: exit 0 = no foreground, window or cursor-clip change.
# NUK_PERF_EXE (optional): a release gallery exe with the test channel, for the benches of steps 1 and 2.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$ScriptsDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$fail = 0
$started = Get-Date
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { Write-Host "PASS $name  $detail" } else { $script:fail++; Write-Host "FAIL $name  $detail" } }

# ---- 1 and 2. the scripts ---------------------------------------------------------------------------------------------------
$summary = [System.Collections.Generic.List[string]]::new()
function Run-Script([string]$name) {
    "==== $name ===="
    $lines = [System.Collections.Generic.List[string]]::new()
    $threw = $false
    try {
        & (Join-Path $ScriptsDir $name) *>&1 | ForEach-Object { $s = "$_"; $lines.Add($s); $s }
    } catch {
        $threw = $true
        "  ($name threw: $_)"
    }
    $failed = @($lines | Where-Object { $_ -match "^FAIL " }).Count
    $closing = @($lines | Where-Object { $_ -match "^\d+ check\(s\) failed" }) | Select-Object -Last 1
    # the script's own count ("N check(s) failed") may be larger than the FAIL lines it printed (a check that fails
    # without a line of its own): take the larger of the two
    if ($closing -match "^(\d+) check\(s\) failed") { $failed = [math]::Max($failed, [int]$Matches[1]) }
    # a script that died before its closing line, or threw with no FAIL line, counts as one failure
    if (-not $closing -or ($threw -and $failed -eq 0)) { $failed = [math]::Max($failed, 1) }
    if ($failed -eq 0) { "PASS $name passes" } else { $script:fail += $failed; "FAIL $name  $failed failed check(s)" }
    foreach ($l in $lines) {
        if ($l -match "^(page pixel per material|\[release\] round|release bench|debug build: p50|PASS release bench|PASS perf|\[release build\]|\[debug build\])" -or $l -match "p95 full") { $script:summary.Add($l) }
    }
}
Run-Script "shots-p4-themes.ps1"
Run-Script "shots-p4-color.ps1"
Run-Script "shots-p4-editor.ps1"
Run-Script "check-phase3.ps1"

# ---- 3. the pictures ----------------------------------------------------------------------------------------------------------
"==== Phase 4 pictures ===="
$Shots4 = if ($env:NUK_SHOTS_DIR) { $env:NUK_SHOTS_DIR } else { Join-Path $Root "docs\design\phase-4-shots" }   # the same folder the shots-p4-*.ps1 scripts write to
# shots-p4-themes.ps1: the steps of its list (check-phase3 rows, section 8.3 of phase-3-widgets.md, and the two Phase 4 pages)
$themes = [ordered]@{
    "themes" = @("default"); "tokens" = @("default"); "shell" = @("default")
    "glass" = @("default", "measure", "perf-regular-6", "perf-lite-20")
    "icon" = @("default"); "button" = @("default", "tooltip")
    "switch" = @("default", "disabled"); "toggle-row" = @("default", "disabled"); "slider" = @("default", "disabled")
    "meter" = @("default", "peaks", "progress"); "text-field" = @("default", "disabled"); "segmented" = @("default", "disabled")
    "select" = @("default", "open", "open-long", "empty")
    "popover" = @("default", "open-start", "open-end", "open-flip")
    "menu" = @("default", "open")
    "toast" = @("default", "toast", "toast-undo", "toast-long")
    "card" = @("default"); "banner" = @("default")
    "dialog" = @("default", "open", "open-busy")
    "title-bar" = @("default", "settings-open")
    "tabs" = @("default", "second")
    "drawer" = @("default", "docked", "overlay")
    "reorder-list" = @("default", "lifted", "dragging")
    "color-field" = @("default")
    "theme-editor" = @("default")
    "typical" = @("calm", "default", "select", "menu", "dialog", "devices", "settings")
}
# shots-p4-color.ps1
$color = @("default", "open", "open-alpha", "bad-hex")
# shots-p4-editor.ps1 (theme-editor-<state>.png; its `default` is also written, over the stub picture of shots-p4-themes)
$editor = @("default", "user", "glass", "glass-regular", "layout", "type", "motion", "app", "check", "colour-open", "dirty",
    "unsaved-dialog", "delete-dialog", "issues", "external", "narrow", "material-none", "material-acrylic", "material-mica",
    "material-mica-alt", "shell-material-none", "shell-material-acrylic", "shell-material-mica", "shell-material-mica-alt",
    "saveflow-preview", "reveal-warnings", "reveal-broken")
$names = @()
foreach ($page in $themes.Keys) { foreach ($s in $themes[$page]) { $names += "$page-$s" } }
foreach ($s in $color) { $names += "color-field-$s" }
foreach ($s in $editor) { $names += "theme-editor-$s" }
$missing = @(); $stale = @(); $count = 0
foreach ($n in ($names | Select-Object -Unique)) {
    foreach ($suffix in @("", "-compare")) {
        $count++
        $f = Join-Path $Shots4 "$n$suffix.png"
        if (-not (Test-Path $f) -or (Get-Item $f).Length -le 10240) { $missing += "$n$suffix.png" }
        elseif ((Get-Item $f).LastWriteTime -lt $started) { $stale += "$n$suffix.png" }
    }
}
Check "every Phase 4 picture exists in both themes (<name>.png and -compare.png) above 10 KB" ($missing.Count -eq 0) "$count pictures; missing: $($missing -join ', ')"
Check "every one of them was written by this run" ($stale.Count -eq 0) "stale: $($stale -join ', ')"

"==== numbers ===="
$summary

"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
