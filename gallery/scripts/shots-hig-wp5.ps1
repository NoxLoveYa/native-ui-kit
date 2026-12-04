# HIG redesign WP5 (theme editor): pictures of every state of the re-laid-out editor (sidebar-style theme list, toolbar row, Segmented
# panes, FormSections, the Type specimen) in both themes, through the control channel (`demo-cmd theme-editor ...`, never input
# events). Three windows, each started quiet with `--compare`, so every `shot` writes the dark main window and the light compare
# window:
#   1100 x 780  the wide layout (a page of 880 px, the list column beside the form): every state
#   940 x 700   the default gallery window (a page of 720 px: the editor's narrow layout, stacked rows, a Select for the themes)
#   640 x 640   a narrow window (the gallery's sidebar is hidden, the editor is 640 px wide)
#   docs/design/phase-hig-shots/theme-editor-<state>.png and -compare.png   (940: theme-editor-940-<state>, 640: theme-editor-640-<state>)
# States: default (Liquid Dark, read-only: the info banner), user, glass, glass-regular, layout, type, type-edited (font.body and
# font.large-title edited: the specimen follows), type-preview-off, motion, app, check (one failing pair), issues (a file with
# warnings: the warn banner), colour-open (the ColorField panel), filter, dirty, unsaved-dialog, delete-dialog, reveal-warnings,
# reveal-broken (the banners with the file action), external (changed on disk while dirty), deleted (deleted on disk), narrow (the
# editor squeezed to 600 px), and the window material switch (Off, Acrylic, Mica, Mica Alt) in the live preview.
# The editor works on a scratch theme folder (`--themes-dir`), so the owner's themes and persisted selection are never touched.
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-hig-wp5.ps1
# Pass = every command answers ok, every picture is larger than 10 KB and written by this run, the specimen picture changes with the
# edit, the window material pixels hold, "0 check(s) failed", and run-watched.ps1 exits 0 (no foreground, window or cursor-clip change).
# Build first:  cargo kit-gui   (run-watched.ps1 builds the same world itself)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
# Write-Host, not output: a function that returns a value must not return the check lines with it
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { Write-Host "PASS $name  $detail" } else { $script:fail++; Write-Host "FAIL $name  $detail" } }
$started = Get-Date
Add-Type -AssemblyName System.Drawing

# ---- the scratch theme folder (seeded before the gallery starts) ---------------------------------------------------------------
$themes = Join-Path $Scratch "themes-hig-wp5"
function Reset-Themes {
    Remove-Item -Recurse -Force $themes -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $themes | Out-Null
    $enc = New-Object System.Text.UTF8Encoding($false)
    $ocean = "{`n  `"`$schema`": `"./schema.json`",`n  `"schema-version`": 2,`n  `"name`": `"Ocean`",`n  `"mode`": `"dark`",`n  `"extends`": `"builtin:liquid-dark`",`n  `"kit`": {`n    `"accent`": `"#3aa0ff`",`n    `"accent-soft`": `"#3aa0ff1f`"`n  }`n}`n"
    [IO.File]::WriteAllText((Join-Path $themes "ocean.json"), $ocean, $enc)
    $script:oceanText = $ocean
    [IO.File]::WriteAllText((Join-Path $themes "child.json"), "{`n  `"`$schema`": `"./schema.json`",`n  `"schema-version`": 2,`n  `"name`": `"Ocean Child`",`n  `"mode`": `"dark`",`n  `"extends`": `"user:ocean`",`n  `"kit`": {`n    `"accent`": `"#ff8800`"`n  }`n}`n", $enc)
    [IO.File]::WriteAllText((Join-Path $themes "dune.json"), "{`n  `"`$schema`": `"./schema.json`",`n  `"schema-version`": 2,`n  `"name`": `"Dune`",`n  `"mode`": `"light`",`n  `"extends`": `"builtin:liquid-light`",`n  `"kit`": {`n    `"accent`": `"#b5651d`"`n  }`n}`n", $enc)
    Copy-Item (Join-Path $Root "gallery\themes-sample\broken.json") (Join-Path $themes "warnings.json")
    [IO.File]::WriteAllText((Join-Path $themes "unreadable.json"), "{ `"name`": ", $enc)
    [IO.File]::WriteAllText((Join-Path $themes "gone.json"), $ocean.Replace("Ocean", "Gone"), $enc)
}

# ---- helpers ---------------------------------------------------------------------------------------------------------------------
function Hex([double[]]$c) { return ("#{0:x2}{1:x2}{2:x2}" -f [int]$c[0], [int]$c[1], [int]$c[2]) }
function Cmd($p, [string]$line, [int]$timeout = 8000) {
    $r = Send-Control $p "demo-cmd theme-editor $line" $timeout
    if (-not $r -or -not $r.ok) { "  (demo-cmd theme-editor $line failed: $($r.error))" }
    return $r
}
function Ok($r) { return ($r -and $r.ok) }
function Events($p) {
    $ev = Send-Control $p "events"
    return @($ev.result.events | Where-Object { $_.page -eq "theme-editor" } | ForEach-Object { "$($_.name):$($_.value)" })
}
function Count-Ev([string[]]$events, [string]$name) { return @($events | Where-Object { $_ -like "${name}:*" -or $_ -eq $name }).Count }
function Clear-Events($p) { $null = Send-Control $p "events clear" }
function Max-Diff([double[]]$a, [double[]]$b) { return (0..2 | ForEach-Object { [math]::Abs($a[$_] - $b[$_]) } | Measure-Object -Maximum).Maximum }
# One picture pair: theme-editor-<prefix><state>.png (dark main window) and ...-compare.png (light compare window).
function Shot($p, [string]$prefix, [string]$state, [int]$wait = 700) {
    Start-Sleep -Milliseconds $wait
    $name = "theme-editor-$prefix$state.png"
    $r = Send-Control $p "shot $(Join-Path $ShotsHig $name)" 30000
    Check "shot $name" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
    foreach ($f in @($r.result.files)) {
        $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
        Check "picture $(Split-Path -Leaf $f.path) > 10 KB, written by this run" ($len -gt 10240 -and (Get-Item $f.path).LastWriteTime -ge $started) "$len bytes"
    }
    return $r
}
# The share of sampled pixels that differ by more than 8 LSB between two pictures of the same size, in a rectangle (x0..x1, y0..y1).
function Pixel-Diff([string]$a, [string]$b, [int]$x0, [int]$y0, [int]$x1, [int]$y1) {
    $ba = [System.Drawing.Bitmap]::FromFile($a); $bb = [System.Drawing.Bitmap]::FromFile($b)
    try {
        if ($ba.Width -ne $bb.Width -or $ba.Height -ne $bb.Height) { return 1.0 }
        $x1 = [math]::Min($x1, $ba.Width - 1); $y1 = [math]::Min($y1, $ba.Height - 1)
        $n = 0; $d = 0
        for ($y = $y0; $y -le $y1; $y += 4) {
            for ($x = $x0; $x -le $x1; $x += 4) {
                $n++
                $ca = $ba.GetPixel($x, $y); $cb = $bb.GetPixel($x, $y)
                if ([math]::Abs($ca.R - $cb.R) + [math]::Abs($ca.G - $cb.G) + [math]::Abs($ca.B - $cb.B) -gt 8) { $d++ }
            }
        }
        return [double]$d / [math]::Max($n, 1)
    } finally { $ba.Dispose(); $bb.Dispose() }
}
function Start-Editor([string]$size, [string]$logName, [int]$quitMs = 480000) {
    $log = Join-Path $Scratch $logName
    $p = Start-Gallery @("--compare", "--page", "theme-editor", "--size", $size, "--themes-dir", $themes) $log @{ NUK_GALLERY_QUIT_MS = $quitMs }
    $h = Wait-MainWindow $p
    Check "[$size] main window opens" ($h -ne [IntPtr]::Zero)
    $two = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 8000 -and -not $two) {
        $r = Send-Control $p "ping"
        if (@($r.result.windows).Count -eq 2) { $two = $r.result } else { Start-Sleep -Milliseconds 100 }
    }
    Check "[$size] two windows (dark main, light compare)" ($null -ne $two) "scale=$($two.scale)"
    $script:scale = [double]$two.scale
    if ($script:scale -le 0) { $script:scale = 1.0 }
    Start-Sleep -Milliseconds 1000
    return $p
}

# ---- 1. the wide layout: every state -----------------------------------------------------------------------------------------------
Reset-Themes
$p = Start-Editor "1100,780" "shots-hig-wp5.log"
try {
    "==== states, 1100 x 780 (the wide layout) ===="
    $r = Cmd $p "state"
    Check "the page opened the selected theme (Liquid Dark, read-only)" ((Ok $r) -and $r.result.open -eq "builtin:liquid-dark" -and -not $r.result.editable) "open=$($r.result.open)"
    $null = Send-Control $p "demo theme-editor default"
    $null = Shot $p "" "default" 900

    $r = Cmd $p "open user:ocean"
    Check "open user:ocean: a user theme with two overrides" ((Ok $r) -and $r.result.open -eq "user:ocean" -and $r.result.overrides -eq 2 -and -not $r.result.dirty) "overrides=$($r.result.overrides)"
    $null = Shot $p "" "user"

    $null = Cmd $p "tab glass"
    $null = Shot $p "" "glass"
    $null = Cmd $p "level regular"
    $null = Shot $p "" "glass-regular"
    $null = Cmd $p "level shared"
    foreach ($tab in "layout", "motion", "app") {
        $r = Cmd $p "tab $tab"
        Check "pane $tab has rows" ((Ok $r) -and $r.result.rows -gt 0) "rows=$($r.result.rows)"
        $null = Shot $p "" $tab
    }

    # the Type pane and its specimen: the specimen follows an edit while Live preview is on
    $r = Cmd $p "tab type"
    Check "pane type has rows" ((Ok $r) -and $r.result.rows -gt 0) "rows=$($r.result.rows)"
    $s1 = Shot $p "" "type"
    $null = Cmd $p "dup builtin:liquid-dark"
    $null = Cmd $p "tab type"
    $s1b = Shot $p "" "type-copy"
    $r = Cmd $p "set kit.font.body 20"
    Check "font.body 20 is applied to the draft (preview on)" ((Ok $r) -and $r.result.preview -and $r.result.dirty) "preview=$($r.result.preview)"
    $r = Cmd $p "set kit.font.large-title 40"
    $s2 = Shot $p "" "type-edited" 900
    $a = @($s1b.result.files | Where-Object { -not $_.compare })[0].path; $b = @($s2.result.files | Where-Object { -not $_.compare })[0].path
    $px0 = [int][math]::Round(240 * $scale); $py0 = [int][math]::Round(300 * $scale)
    $frac = Pixel-Diff $a $b $px0 $py0 ([int]([math]::Round(1090 * $scale))) ([int]([math]::Round(770 * $scale)))
    Check "the specimen follows the edit (the Type pane's picture changed: $([math]::Round($frac * 100, 1)) % of the sampled pixels)" ($frac -gt 0.02) "diff $frac"
    $null = Cmd $p "preview off"
    $s3 = Shot $p "" "type-preview-off" 900
    $c = @($s3.result.files | Where-Object { -not $_.compare })[0].path
    $frac2 = Pixel-Diff $b $c $px0 $py0 ([int]([math]::Round(1090 * $scale))) ([int]([math]::Round(770 * $scale)))
    Check "with Live preview off the window is the app's theme again (the specimen changed back: $([math]::Round($frac2 * 100, 1)) %)" ($frac2 -gt 0.02) "diff $frac2"
    $null = Cmd $p "preview on"
    $null = Cmd $p "revert"
    $null = Cmd $p "delete user:liquid-dark-copy"

    # the Check pane with a failing pair family
    $null = Cmd $p "open user:ocean"
    $r = Cmd $p "state"
    $baseFails = [int]$r.result.fails
    $r = Cmd $p "set kit.label-tertiary #202225"
    Check "a label-tertiary of #202225 fails more contrast pairs than Ocean's own $baseFails" ((Ok $r) -and $r.result.fails -gt $baseFails) "fails=$($r.result.fails)"
    $null = Cmd $p "tab check"
    $null = Shot $p "" "check"
    $null = Cmd $p "undo"

    # the colour panel of the accent
    $null = Cmd $p "tab colours"
    $r = Cmd $p "filter accent"
    Check "the filter keeps only the rows with 'accent' in their path" ((Ok $r) -and $r.result.rows -ge 2 -and $r.result.rows -le 4) "rows=$($r.result.rows)"
    $null = Shot $p "" "filter"
    $null = Send-Control $p "demo theme-editor colour-open"
    $null = Shot $p "" "colour-open" 1100
    $null = Send-Control $p "demo theme-editor default"
    Start-Sleep -Milliseconds 500
    $null = Cmd $p "filter"

    # unsaved changes, and the two dialogs
    $null = Cmd $p "set kit.system-red #ff00aa"
    $null = Shot $p "" "dirty"
    $r = Cmd $p "ui-open builtin:liquid-light"
    Check "opening another theme while dirty asks (the Unsaved dialog)" ((Ok $r) -and $r.result.dialog -eq "unsaved" -and $r.result.state.open -eq "user:ocean") "dialog=$($r.result.dialog)"
    $null = Shot $p "" "unsaved-dialog" 1000
    $r = Cmd $p "ui-answer cancel"
    Check "Cancel keeps the draft and ends the dialog" ((Ok $r) -and $r.result.dialog -eq "" -and $r.result.state.dirty -and $r.result.state.open -eq "user:ocean")
    $r = Cmd $p "ui-open builtin:liquid-light"
    $r = Cmd $p "ui-answer discard"
    Check "Discard opens the other theme and drops the change" ((Ok $r) -and $r.result.state.open -eq "builtin:liquid-light" -and -not $r.result.state.dirty) "open=$($r.result.state.open)"
    $null = Cmd $p "open user:ocean"
    $r = Cmd $p "ui-delete user:ocean"
    Check "Delete asks first (the Delete dialog)" ((Ok $r) -and $r.result.dialog -eq "delete") "dialog=$($r.result.dialog)"
    $null = Shot $p "" "delete-dialog" 1000
    $r = Cmd $p "ui-answer cancel"
    Check "Cancel keeps the theme" ((Ok $r) -and $r.result.dialog -eq "" -and (Test-Path (Join-Path $themes "ocean.json")))

    # banners: a file with warnings, a broken file (the file action in the banner), a change on disk, a file deleted on disk
    $r = Cmd $p "open user:warnings"
    Check "a file with three warnings opens with them" ((Ok $r) -and $r.result.issues -eq 3) "issues=$($r.result.issues)"
    $null = Cmd $p "tab issues"
    $null = Shot $p "" "issues"
    $null = Cmd $p "tab colours"
    Clear-Events $p
    $r = Cmd $p "ui-reveal"
    Check "a file with problems: its banner offers the file action (banner_file)" ((Ok $r) -and $r.result.banner_file)
    $null = Shot $p "" "reveal-warnings"
    $r = Cmd $p "open user:unreadable"
    Check "an unreadable file opens read-only with the action in its banner" ((Ok $r) -and -not $r.result.editable) "open=$($r.result.open)"
    $r = Cmd $p "ui-reveal"
    Check "a broken file: banner_file" ((Ok $r) -and $r.result.banner_file)
    $null = Shot $p "" "reveal-broken"

    $null = Cmd $p "open user:ocean"
    $null = Cmd $p "set kit.system-orange #ffcc00"
    Clear-Events $p
    [IO.File]::WriteAllText((Join-Path $themes "ocean.json"), $oceanText.Replace("#3aa0ff1f", "#3aa0ff2f"), (New-Object System.Text.UTF8Encoding($false)))
    $sw = [Diagnostics.Stopwatch]::StartNew(); $ev = @()
    while ($sw.ElapsedMilliseconds -lt 4000 -and (Count-Ev $ev "external-change") -eq 0) { Start-Sleep -Milliseconds 100; $ev = Events $p }
    Check "a change on disk while the draft is dirty raises external-change" ((Count-Ev $ev "external-change") -ge 1) ($ev -join ",")
    $null = Shot $p "" "external"
    $null = Cmd $p "revert"
    $null = Cmd $p "open user:gone"
    $null = Cmd $p "set kit.system-orange #ffcc00"
    Clear-Events $p
    Remove-Item (Join-Path $themes "gone.json")
    $sw = [Diagnostics.Stopwatch]::StartNew(); $ev = @()
    while ($sw.ElapsedMilliseconds -lt 4000 -and (Count-Ev $ev "external-change") -eq 0) { Start-Sleep -Milliseconds 100; $ev = Events $p }
    Check "a file deleted on disk while the draft is dirty raises external-change" ((Count-Ev $ev "external-change") -ge 1) ($ev -join ",")
    $null = Shot $p "" "deleted"
    $null = Cmd $p "revert"

    # the narrow editor (the component squeezed to 600 px inside a wide window)
    $null = Cmd $p "open user:ocean"
    $null = Cmd $p "tab colours"
    $null = Send-Control $p "demo theme-editor narrow"
    $null = Shot $p "" "narrow" 900
    $null = Cmd $p "tab type"
    $null = Shot $p "" "narrow-type" 700
    $null = Send-Control $p "demo theme-editor default"
    Start-Sleep -Milliseconds 500

    # the window material in the live preview: Off, Acrylic, Mica, Mica Alt
    "==== window material (a draft of Liquid Dark in the live preview) ===="
    $r = Cmd $p "dup builtin:liquid-dark"
    Check "dup builtin:liquid-dark opens the copy" ((Ok $r) -and $r.result.id -eq "user:liquid-dark-copy" -and $r.result.state.editable) "id=$($r.result.id)"
    $null = Cmd $p "tab glass"
    $null = Cmd $p "level shared"
    # a page pixel: the right margin of the editor (no list, no field, no scroll thumb there), 100 px below the top of the window
    $px = [int][math]::Round(1094 * $scale); $py = [int][math]::Round(100 * $scale)
    $page = @{}
    foreach ($m in "none", "acrylic", "mica", "mica-alt") {
        Clear-Events $p
        $r = Cmd $p "set kit.window-backdrop $m"
        Start-Sleep -Milliseconds 900
        $pr = Send-Control $p "pixel $px $py"
        $page[$m] = @($pr.result.r, $pr.result.g, $pr.result.b)
        $ev = Events $p
        Check "window material ${m}: the preview applied it (previewed)" ((Ok $r) -and (Count-Ev $ev "previewed") -ge 1) "events=$($ev -join ',')"
        Check "window material ${m}: page pixel $(Hex $page[$m])" ((Ok $pr) -and $pr.ok) "alpha $($pr.result.a)"
        $null = Shot $p "" "material-$m" 300
    }
    Check "Off: the page is opaque bg (#090b0e +-3)" ((Max-Diff $page["none"] @(9, 11, 14)) -le 3) (Hex $page["none"])
    Check "Mica: bg over the Mica fallback (#141517 +-3)" ((Max-Diff $page["mica"] @(20, 21, 23)) -le 3) (Hex $page["mica"])
    Check "Off and Mica differ" ((Max-Diff $page["none"] $page["mica"]) -ge 6) "$(Hex $page['none']) vs $(Hex $page['mica'])"
    "page pixel per material: none $(Hex $page['none'])  acrylic $(Hex $page['acrylic'])  mica $(Hex $page['mica'])  mica-alt $(Hex $page['mica-alt'])"
    $null = Cmd $p "revert"
    $null = Cmd $p "delete user:liquid-dark-copy"
} finally {
    Stop-Gallery $p
}

# ---- 2. the default gallery window (the editor's narrow layout) ---------------------------------------------------------------------
Reset-Themes
$p = Start-Editor "940,700" "shots-hig-wp5-940.log" 240000
try {
    "==== states, 940 x 700 (a page of 720 px: the narrow layout) ===="
    $null = Send-Control $p "demo theme-editor default"
    $null = Shot $p "940-" "default" 900
    $null = Cmd $p "open user:ocean"
    $null = Shot $p "940-" "user"
    foreach ($tab in "glass", "layout", "type", "check") {
        $r = Cmd $p "tab $tab"
        Check "940: pane $tab answers" ((Ok $r))
        $null = Shot $p "940-" $tab
    }
    $null = Cmd $p "tab colours"
    $null = Send-Control $p "demo theme-editor colour-open"
    $null = Shot $p "940-" "colour-open" 1100
    $null = Send-Control $p "demo theme-editor default"
    Start-Sleep -Milliseconds 500
    $null = Cmd $p "set kit.system-red #ff00aa"
    $null = Shot $p "940-" "dirty"
    $r = Cmd $p "ui-open builtin:liquid-light"
    $null = Shot $p "940-" "unsaved-dialog" 1000
    $r = Cmd $p "ui-answer cancel"
    $r = Cmd $p "ui-delete user:ocean"
    $null = Shot $p "940-" "delete-dialog" 1000
    $r = Cmd $p "ui-answer cancel"
    $null = Cmd $p "revert"
    $null = Cmd $p "open user:warnings"
    $null = Shot $p "940-" "reveal-warnings"
} finally {
    Stop-Gallery $p
}

# ---- 3. a narrow window ---------------------------------------------------------------------------------------------------------------
Reset-Themes
$p = Start-Editor "640,640" "shots-hig-wp5-640.log" 240000
try {
    "==== states, 640 x 640 (the gallery's sidebar hidden) ===="
    $null = Send-Control $p "demo theme-editor default"
    $null = Shot $p "640-" "default" 900
    $null = Cmd $p "open user:ocean"
    $null = Shot $p "640-" "user"
    foreach ($tab in "type", "check") {
        $null = Cmd $p "tab $tab"
        $null = Shot $p "640-" $tab
    }
    $null = Cmd $p "tab colours"
    $null = Cmd $p "set kit.system-red #ff00aa"
    $null = Shot $p "640-" "dirty"
    $null = Cmd $p "revert"
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
