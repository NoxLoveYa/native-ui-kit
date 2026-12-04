# Phase 4 WP4: the theme editor page. Pictures of its states in both themes, the editor flows through the control channel
# (`demo-cmd theme-editor ...`, never input events), and the objective checks of phase-4-themes-editor.md 10.3:
#   - the states of 6.12, and the window material cycle Off, Acrylic, Mica, Mica Alt in the live preview (a picture of each, and
#     the page pixel);
#   - the save flow: duplicate Liquid Dark, set the accent (the preview reaches this window and not the compare window), save:
#     the file holds only the override, exactly one `saved`, and nothing after the write-through (no echo apply, no list
#     change, no flicker event) while the folder watcher reports the same bytes; undo and redo after the save;
#   - duplicate, rename (the file is renamed, `extends` of a dependant is rewritten, the selection moves, no `fallback`) and
#     delete (a selected theme: no `fallback`) on scratch files;
#   - "Open the file in its folder": `ui-reveal` logs `reveal-requested <path>` (the absolute path of the file) in a quiet run and
#     never opens Explorer; nothing for a built-in; pictures of the banner of a file with problems and of a broken file;
#   - an external edit of the open file: a clean draft is reloaded, a dirty one raises `external-change`;
#   - the bench: 100 finished edits of the accent, timed one by one (debug: recorded; release decides, p95 <= 4 ms).
# The editor works on a scratch theme folder (`--themes-dir`, `%TEMP%\nuk-gallery-checks\themes-p4-editor`), so the owner's
# `%APPDATA%\dev.nuk.gallery\themes` and persisted selection are never touched (a `--themes-dir` run persists nothing).
# Quiet, `--compare --size 1100,780` (a page of 931 px: the wide layout; the `narrow` state squeezes the editor to 600 px):
# every `shot` writes the dark main window and the light compare window
#   docs/design/phase-4-shots/theme-editor-<state>.png and theme-editor-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-p4-editor.ps1
# Pass = every command answers ok, every picture is larger than 10 KB and written by this run, the objective checks hold,
# "0 check(s) failed", and run-watched.ps1 exits 0 (no foreground, window or cursor-clip change).
# NUK_PERF_EXE (optional): a release gallery exe with the test channel for the release bench, instead of building one with
# Build-TestGallery -Release (into the normal target\release; the exe is copied to target\gui-test\nuk-gallery-release.exe).
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
# Write-Host, not output: a function that returns a value (Start-Editor, Shot) must not return the check lines with it
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { Write-Host "PASS $name  $detail" } else { $script:fail++; Write-Host "FAIL $name  $detail" } }
function F([double]$v) { return ("{0:N2}" -f $v) }
$Shots4 = if ($env:NUK_SHOTS_DIR) { $env:NUK_SHOTS_DIR } else { Join-Path $Root "docs\design\phase-4-shots" }
New-Item -ItemType Directory -Force $Shots4 | Out-Null
$started = Get-Date
Add-Type -AssemblyName System.Drawing

# ---- the scratch theme folder (seeded before the gallery starts, so no file is "new" to it) --------------------------------
$themes = Join-Path $Scratch "themes-p4-editor"
Remove-Item -Recurse -Force $themes -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $themes | Out-Null
$enc = New-Object System.Text.UTF8Encoding($false)
function Write-Theme([string]$stem, [string]$text) { [IO.File]::WriteAllText((Join-Path $themes "$stem.json"), $text, $enc) }
# Ocean: a user theme with two overrides, in the form the editor itself writes.
$oceanText = "{`n  `"`$schema`": `"./schema.json`",`n  `"schema-version`": 2,`n  `"name`": `"Ocean`",`n  `"mode`": `"dark`",`n  `"extends`": `"builtin:liquid-dark`",`n  `"kit`": {`n    `"accent`": `"#3aa0ff`",`n    `"accent-soft`": `"#3aa0ff1f`"`n  }`n}`n"
Write-Theme "ocean" $oceanText
# A theme that extends Ocean: deleting or renaming Ocean concerns it.
Write-Theme "child" "{`n  `"`$schema`": `"./schema.json`",`n  `"schema-version`": 2,`n  `"name`": `"Ocean Child`",`n  `"mode`": `"dark`",`n  `"extends`": `"user:ocean`",`n  `"kit`": {`n    `"accent`": `"#ff8800`"`n  }`n}`n"
# A file with three warnings (an unknown key, a number out of range, a bad colour).
Copy-Item (Join-Path $Root "gallery\themes-sample\broken.json") (Join-Path $themes "warnings.json")
# A file that cannot be read (JSON syntax): its banner offers "Open the file in its folder".
Write-Theme "unreadable" "{ `"name`": "

# ---- helpers ---------------------------------------------------------------------------------------------------------------
function Hex([double[]]$c) { return ("#{0:x2}{1:x2}{2:x2}" -f [int]$c[0], [int]$c[1], [int]$c[2]) }
function Cmd($p, [string]$line, [int]$timeout = 8000) {
    $r = Send-Control $p "demo-cmd theme-editor $line" $timeout
    if (-not $r -or -not $r.ok) { "  (demo-cmd theme-editor $line failed: $($r.error))" }
    return $r
}
function Ok($r) { return ($r -and $r.ok) }
# The theme-editor events since the last clear, as "name:value".
function Events($p) {
    $ev = Send-Control $p "events"
    return @($ev.result.events | Where-Object { $_.page -eq "theme-editor" } | ForEach-Object { "$($_.name):$($_.value)" })
}
function Count-Ev([string[]]$events, [string]$name) { return @($events | Where-Object { $_ -like "${name}:*" -or $_ -eq $name }).Count }
function Clear-Events($p) { $null = Send-Control $p "events clear" }
function Shot($p, [string]$state, [int]$wait = 700) {
    Start-Sleep -Milliseconds $wait
    $name = "theme-editor-$state.png"
    $r = Send-Control $p "shot $(Join-Path $Shots4 $name)" 30000
    Check "shot $name" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
    foreach ($f in @($r.result.files)) {
        $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
        Check "picture $(Split-Path -Leaf $f.path) > 10 KB, written by this run" ($len -gt 10240 -and (Get-Item $f.path).LastWriteTime -ge $started) "$len bytes"
    }
    return $r
}
function Pixel-Of([string]$png, [int]$x, [int]$y) {
    $bmp = [System.Drawing.Bitmap]::FromFile($png)
    try { $c = $bmp.GetPixel($x, $y); return @($c.R, $c.G, $c.B) } finally { $bmp.Dispose() }
}
function Max-Diff([double[]]$a, [double[]]$b) { return (0..2 | ForEach-Object { [math]::Abs($a[$_] - $b[$_]) } | Measure-Object -Maximum).Maximum }

function Start-Editor([string]$galleryExe, [string]$logName) {
    # not named $exe: PowerShell variables are case-insensitive and Start-Gallery reads the script's $Exe
    if ($galleryExe) { $script:Exe = $galleryExe }
    $log = Join-Path $Scratch $logName
    $p = Start-Gallery @("--compare", "--page", "theme-editor", "--size", "1100,780", "--themes-dir", $themes) $log @{ NUK_GALLERY_QUIT_MS = 420000 }
    $h = Wait-MainWindow $p
    Check "main window opens" ($h -ne [IntPtr]::Zero)
    $two = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 8000 -and -not $two) {
        $r = Send-Control $p "ping"
        if (@($r.result.windows).Count -eq 2) { $two = $r.result } else { Start-Sleep -Milliseconds 100 }
    }
    Check "two windows (dark main, light compare)" ($null -ne $two) "scale=$($two.scale)"
    $script:scale = [double]$two.scale
    if ($script:scale -le 0) { $script:scale = 1.0 }
    Start-Sleep -Milliseconds 1000
    return $p
}

$p = Start-Editor $null "shots-p4-editor.log"
# A page pixel with nothing drawn on it: the right margin of the editor, 100 px below the top of the 1100 px wide window. (The
# HIG v2 gallery has a 220 px sidebar where the old nav column's padding was, so the old pixel (164, 300) is the sidebar's glass.)
# A pixel of the page itself, 6 px inside the right edge of the gallery page and 52 px under its top (the editor's right margin at the Name row): its place comes from `geom gallery-page`, not from a fixed position.
$gp = (Send-Control $p "geom gallery-page").result
$px = [int][math]::Round($gp.x + $gp.w - 6 * $scale); $py = [int][math]::Round($gp.y + 52 * $scale)
try {
    # ---- 1. the states of 6.12 ----------------------------------------------------------------------------------------------
    "==== states ===="
    $r = Cmd $p "state"
    Check "the page opened the selected theme (Liquid Dark, read-only)" ((Ok $r) -and $r.result.open -eq "builtin:liquid-dark" -and -not $r.result.editable) "open=$($r.result.open)"
    $null = Send-Control $p "demo theme-editor default"
    $null = Shot $p "default" 900

    $r = Cmd $p "open user:ocean"
    Check "open user:ocean: a user theme with two overrides" ((Ok $r) -and $r.result.open -eq "user:ocean" -and $r.result.overrides -eq 2 -and -not $r.result.dirty) "overrides=$($r.result.overrides)"
    $null = Shot $p "user"

    $null = Cmd $p "tab glass"
    $null = Shot $p "glass"
    $null = Cmd $p "level regular"
    $null = Shot $p "glass-regular"
    $null = Cmd $p "level shared"
    foreach ($tab in "layout", "type", "motion", "app") {
        $r = Cmd $p "tab $tab"
        Check "tab $tab has rows" ((Ok $r) -and $r.result.rows -gt 0) "rows=$($r.result.rows)"
        $null = Shot $p $tab
    }

    # the Check tab with a failing pair family: a label-tertiary text almost as dark as the page (Ocean itself already fails one pair)
    $r = Cmd $p "state"
    $baseFails = [int]$r.result.fails
    $r = Cmd $p "set kit.label-tertiary #202225"
    Check "a faint of #202225 fails more contrast pairs than Ocean's own $baseFails" ((Ok $r) -and $r.result.fails -gt $baseFails) "fails=$($r.result.fails)"
    $null = Cmd $p "tab check"
    $null = Shot $p "check"
    $r = Cmd $p "contrast"
    Check "contrast lists the failing pairs (T3 label-tertiary on the page among them)" ((Ok $r) -and ($r.result.fails -contains "T3")) "fails=$($r.result.fails -join ',')"
    $null = Cmd $p "undo"
    $r = Cmd $p "state"
    Check "undo gives back Ocean's own failures ($baseFails) and a clean draft" ((Ok $r) -and $r.result.fails -eq $baseFails -and -not $r.result.dirty) "fails=$($r.result.fails) dirty=$($r.result.dirty)"

    # the colour panel of the accent
    $null = Cmd $p "tab colours"
    $r = Cmd $p "filter accent"                          # the accent rows at the top, so its panel opens under its row
    Check "the filter keeps only the rows with 'accent' in their path" ((Ok $r) -and $r.result.rows -ge 2 -and $r.result.rows -le 4) "rows=$($r.result.rows)"
    $null = Send-Control $p "demo theme-editor colour-open"
    $null = Shot $p "colour-open" 1100
    $null = Send-Control $p "demo theme-editor default"
    Start-Sleep -Milliseconds 500
    $null = Cmd $p "filter"

    # unsaved changes, and the two dialogs
    $null = Cmd $p "set kit.system-red #ff00aa"
    $null = Shot $p "dirty"
    $r = Cmd $p "ui-open builtin:liquid-light"
    Check "opening another theme while dirty asks (the Unsaved dialog)" ((Ok $r) -and $r.result.dialog -eq "unsaved" -and $r.result.state.open -eq "user:ocean") "dialog=$($r.result.dialog)"
    $null = Shot $p "unsaved-dialog" 1000
    $r = Cmd $p "ui-answer cancel"
    Check "Cancel keeps the draft and ends the dialog" ((Ok $r) -and $r.result.dialog -eq "" -and $r.result.state.dirty -and $r.result.state.open -eq "user:ocean")
    $r = Cmd $p "ui-open builtin:liquid-light"
    $r = Cmd $p "ui-answer discard"
    Check "Discard opens the other theme and drops the change" ((Ok $r) -and $r.result.state.open -eq "builtin:liquid-light" -and -not $r.result.state.dirty) "open=$($r.result.state.open)"
    $null = Cmd $p "open user:ocean"
    $r = Cmd $p "ui-delete user:ocean"
    Check "Delete asks first (the Delete dialog)" ((Ok $r) -and $r.result.dialog -eq "delete") "dialog=$($r.result.dialog)"
    $null = Shot $p "delete-dialog" 1000
    $r = Cmd $p "ui-answer cancel"
    Check "Cancel keeps the theme" ((Ok $r) -and $r.result.dialog -eq "" -and (Test-Path (Join-Path $themes "ocean.json")))

    # a file with warnings
    $r = Cmd $p "open user:warnings"
    Check "a file with three warnings opens with them" ((Ok $r) -and $r.result.issues -eq 3) "issues=$($r.result.issues)"
    $null = Cmd $p "tab issues"
    $null = Shot $p "issues"
    $null = Cmd $p "tab colours"

    # "Open the file in its folder" (J6): the component's callback (`ui-reveal`) raises the editor's `reveal` event with the
    # absolute path of the file. A quiet run must not open Explorer (it takes the foreground): the gallery logs
    # `reveal-requested` with the path instead. A built-in has no file: nothing is raised.
    "==== open the file in its folder ===="
    function Reveals() { return @(Read-Log | Where-Object { $_.ev -eq "reveal-requested" }) }
    function Reveal-Events($p) { $ev = Events $p; return @($ev | Where-Object { $_ -like "reveal:*" }) }
    Clear-Events $p
    $none = (Reveals).Count
    $null = Cmd $p "open builtin:liquid-dark"
    $r = Cmd $p "ui-reveal"
    Check "a built-in has no file: the action has nothing to show (has_file false) and raises no reveal" ((Ok $r) -and -not $r.result.has_file -and -not $r.result.banner_file -and (Reveals).Count -eq $none -and (Reveal-Events $p).Count -eq 0) "reveal-requested lines: $((Reveals).Count - $none)"

    $ocean = Join-Path $themes "ocean.json"
    $null = Cmd $p "open user:ocean"
    $r = Cmd $p "ui-reveal"
    $hit = @(Reveals | Select-Object -Skip $none)
    Check "a user theme: ui-reveal logs one reveal-requested with the absolute path of its file" ((Ok $r) -and $r.result.has_file -and $hit.Count -eq 1 -and $hit[0].path -eq $ocean -and [IO.Path]::IsPathRooted($hit[0].path)) "path=$($hit[0].path)"
    Check "and the editor reported reveal:<path>" ((Reveal-Events $p) -contains "reveal:$ocean") ((Reveal-Events $p) -join ",")

    $warn = Join-Path $themes "warnings.json"
    $null = Cmd $p "open user:warnings"
    $r = Cmd $p "ui-reveal"
    $hit = @(Reveals | Select-Object -Skip $none)
    Check "a file with problems: its banner offers the action (banner_file) and the path is its file" ((Ok $r) -and $r.result.banner_file -and $hit.Count -eq 2 -and $hit[1].path -eq $warn) "path=$($hit[1].path)"
    $null = Shot $p "reveal-warnings"

    $unreadable = Join-Path $themes "unreadable.json"
    $r = Cmd $p "open user:unreadable"
    Check "an unreadable file opens read-only (not editable) with the action in its banner" ((Ok $r) -and -not $r.result.editable) "open=$($r.result.open)"
    $r = Cmd $p "ui-reveal"
    $hit = @(Reveals | Select-Object -Skip $none)
    Check "a broken file: ui-reveal logs its path" ((Ok $r) -and $r.result.banner_file -and $hit.Count -eq 3 -and $hit[2].path -eq $unreadable) "path=$($hit[2].path)"
    $null = Shot $p "reveal-broken"
    $null = Cmd $p "open user:ocean"

    # a change on disk
    $null = Cmd $p "open user:ocean"
    $null = Cmd $p "set kit.system-orange #ffcc00"
    Clear-Events $p
    [IO.File]::WriteAllText((Join-Path $themes "ocean.json"), $oceanText.Replace("#3aa0ff1f", "#3aa0ff2f"), $enc)
    $sw = [Diagnostics.Stopwatch]::StartNew(); $ev = @()
    while ($sw.ElapsedMilliseconds -lt 4000 -and (Count-Ev $ev "external-change") -eq 0) { Start-Sleep -Milliseconds 100; $ev = Events $p }
    Check "a change on disk while the draft is dirty raises external-change" ((Count-Ev $ev "external-change") -ge 1) ($ev -join ",")
    $null = Shot $p "external"
    $null = Cmd $p "revert"
    Clear-Events $p
    [IO.File]::WriteAllText((Join-Path $themes "ocean.json"), $oceanText, $enc)
    $sw = [Diagnostics.Stopwatch]::StartNew(); $ev = @()
    while ($sw.ElapsedMilliseconds -lt 4000 -and (Count-Ev $ev "reloaded") -eq 0) { Start-Sleep -Milliseconds 100; $ev = Events $p }
    Check "a change on disk while the draft is clean reloads it silently (reloaded)" ((Count-Ev $ev "reloaded") -ge 1 -and (Count-Ev $ev "external-change") -eq 0) ($ev -join ",")

    # the narrow layout
    $null = Cmd $p "tab colours"
    $null = Send-Control $p "demo theme-editor narrow"
    $null = Shot $p "narrow" 900
    $null = Send-Control $p "demo theme-editor default"
    Start-Sleep -Milliseconds 500

    # ---- 2. the window material in the live preview: Off, Acrylic, Mica, Mica Alt ----------------------------------------------
    "==== window material (a draft of Liquid Dark in the live preview) ===="
    $r = Cmd $p "dup builtin:liquid-dark"
    Check "dup builtin:liquid-dark opens the copy" ((Ok $r) -and $r.result.id -eq "user:liquid-dark-copy" -and $r.result.state.editable) "id=$($r.result.id)"
    $null = Cmd $p "tab glass"
    $null = Cmd $p "level shared"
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
        $null = Shot $p "material-$m" 300
    }
    # Off: the page is opaque, bg of Liquid Dark (#090b0e) itself; Mica: bg over #202020 = #141517; Mica Alt: bg over #0a0a0a.
    Check "Off: the page is opaque bg (#090b0e +-3)" ((Max-Diff $page["none"] @(9, 11, 14)) -le 3) (Hex $page["none"])
    Check "Mica: bg over the Mica fallback (#141517 +-3)" ((Max-Diff $page["mica"] @(20, 21, 23)) -le 3) (Hex $page["mica"])
    # An inactive window (every quiet window) shows the system's own fallback for Mica Alt and Acrylic, which is not the
    # WinUI fill the resolver's floors assume: recorded, not asserted (the owner's check 1 looks at it over a wallpaper).
    Check "Off and Mica differ" ((Max-Diff $page["none"] $page["mica"]) -ge 6) "$(Hex $page['none']) vs $(Hex $page['mica'])"
    "page pixel per material: none $(Hex $page['none'])  acrylic $(Hex $page['acrylic'])  mica $(Hex $page['mica'])  mica-alt $(Hex $page['mica-alt'])"
    $null = Cmd $p "revert"

    # The same switch on the Shell page (the app's override of every theme's window-backdrop). Leaving the editor page ends
    # its preview, so the windows show the selected theme (Liquid Dark) here.
    "==== window material from the Shell page ===="
    $null = Send-Control $p "page shell"
    Start-Sleep -Milliseconds 900
    $shell = @{}
    foreach ($m in "none", "acrylic", "mica", "mica-alt") {
        $r = Send-Control $p "material $m"
        Start-Sleep -Milliseconds 900
        $pr = Send-Control $p "pixel $px $py"
        $shell[$m] = @($pr.result.r, $pr.result.g, $pr.result.b)
        Check "Shell page, material ${m}: the switch answers and the page shows it ($(Hex $shell[$m]))" ((Ok $r) -and $r.result.backdrop -eq ($m -replace "-", "")) "backdrop=$($r.result.backdrop)"
        $null = Shot $p "shell-material-$m" 300
    }
    Check "Shell page: Off is the opaque bg (#090b0e +-3)" ((Max-Diff $shell["none"] @(9, 11, 14)) -le 3) (Hex $shell["none"])
    Check "Shell page: Mica is bg over the Mica fallback (#141517 +-3)" ((Max-Diff $shell["mica"] @(20, 21, 23)) -le 3) (Hex $shell["mica"])
    Check "Shell page and editor agree on Off and Acrylic" (((Max-Diff $shell["none"] $page["none"]) -le 2) -and ((Max-Diff $shell["acrylic"] $page["acrylic"]) -le 2)) "shell $(Hex $shell['none']) $(Hex $shell['acrylic']) editor $(Hex $page['none']) $(Hex $page['acrylic'])"
    $null = Send-Control $p "material mica"
    $null = Send-Control $p "page theme-editor"
    Start-Sleep -Milliseconds 900

    # ---- 3. the save flow ---------------------------------------------------------------------------------------------------
    "==== save flow ===="
    $null = Cmd $p "tab colours"
    $g = Send-Control $p "geom te-accent"
    Check "the page reports the accent chip" ((Ok $g)) "x=$($g.result.x) y=$($g.result.y) w=$($g.result.w)"
    $cx = [int][math]::Round($g.result.x + $g.result.w / 2); $cy = [int][math]::Round($g.result.y + $g.result.h / 2)
    Clear-Events $p
    $r = Cmd $p "set kit.accent #3aa0ff"
    Start-Sleep -Milliseconds 700
    $ev = Events $p
    Check "setting the accent previews the draft (previewed, no applied)" ((Count-Ev $ev "previewed") -ge 1 -and (Count-Ev $ev "applied") -eq 0) ($ev -join ",")
    $pr = Send-Control $p "pixel $cx $cy"
    Check "the preview reached this window: its accent chip is #3aa0ff" ((Ok $pr) -and $pr.result.hex -eq "#3aa0ff") "main chip $($pr.result.hex)"
    $s = Shot $p "saveflow-preview" 300
    $cmp = @($s.result.files | Where-Object { $_.compare }) | Select-Object -First 1
    if ($cmp) {
        $c = Pixel-Of $cmp.path $cx $cy
        Check "the compare window (fixed to Liquid Light) did not change: its chip is #077066" ((Max-Diff $c @(7, 112, 102)) -le 3) "compare chip $(Hex $c)"
    } else { Check "compare picture exists" $false }
    $r = Cmd $p "state"
    $dirtyHash = $r.result.hash
    Check "the draft is dirty with one override and a Save is possible" ((Ok $r) -and $r.result.dirty -and $r.result.overrides -eq 1 -and $r.result.can_save)

    Clear-Events $p
    $r = Cmd $p "save"
    Check "save answers ok" ((Ok $r) -and -not $r.result.dirty) "dirty=$($r.result.dirty)"
    $after = Events $p                                   # what the write-through itself reported
    Start-Sleep -Milliseconds 1000                       # the folder watcher reports the same bytes about 150 ms later
    $later = Events $p
    Check "exactly one saved" ((Count-Ev $later "saved") -eq 1) ($later -join ",")
    Check "no applied after the save (no echo apply)" ((Count-Ev $later "applied") -eq 0) ($later -join ",")
    Check "nothing after the write-through: the watcher's echo changed nothing (no list-changed, no previewed, no flicker)" (($after -join ",") -eq ($later -join ",")) "at once: $($after -join ',')  after 1 s: $($later -join ',')"
    $f = Cmd $p "file"
    $expected = "{`n  `"`$schema`": `"./schema.json`",`n  `"schema-version`": 2,`n  `"name`": `"Liquid Dark copy`",`n  `"mode`": `"dark`",`n  `"extends`": `"builtin:liquid-dark`",`n  `"kit`": {`n    `"accent`": `"#3aa0ff`"`n  }`n}`n"
    Check "the file is the minimal JSON (only the override)" ((Ok $f) -and $f.result.text -eq $expected) ($f.result.text -replace "`n", "|")
    $onDisk = [IO.File]::ReadAllText((Join-Path $themes "liquid-dark-copy.json"))
    $kitKeys = @((ConvertFrom-Json $onDisk).kit.PSObject.Properties.Name)
    Check "the file holds one kit key, accent" ($kitKeys.Count -eq 1 -and $kitKeys[0] -eq "accent") ($kitKeys -join ",")
    $r = Cmd $p "state"
    $savedHash = $r.result.hash
    $null = Cmd $p "undo"
    $r = Cmd $p "state"
    Check "undo after the save makes the draft dirty again, without the override" ((Ok $r) -and $r.result.dirty -and $r.result.overrides -eq 0) "dirty=$($r.result.dirty) overrides=$($r.result.overrides)"
    $null = Cmd $p "redo"
    $r = Cmd $p "state"
    Check "redo gives back the saved draft (clean, same hash)" ((Ok $r) -and -not $r.result.dirty -and $r.result.overrides -eq 1 -and $r.result.hash -eq $savedHash) "dirty=$($r.result.dirty) hash $($r.result.hash) vs saved $savedHash"

    # ---- 4. duplicate, rename, delete on scratch files ------------------------------------------------------------------------
    "==== duplicate, rename, delete ===="
    Clear-Events $p
    $r = Cmd $p "dup user:ocean"
    Check "dup user:ocean writes ocean-copy.json with Ocean's overrides" ((Ok $r) -and $r.result.id -eq "user:ocean-copy" -and (Test-Path (Join-Path $themes "ocean-copy.json"))) "id=$($r.result.id)"
    $copyText = [IO.File]::ReadAllText((Join-Path $themes "ocean-copy.json"))
    $copyKit = @((ConvertFrom-Json $copyText).kit.PSObject.Properties.Name)
    Check "the copy has the same overrides and extends the same base" (($copyKit -join ",") -eq "accent,accent-soft" -and $copyText.Contains("builtin:liquid-dark")) ($copyKit -join ",")
    Check "duplicated is reported" ((Count-Ev (Events $p) "duplicated") -eq 1) ((Events $p) -join ",")
    $r = Cmd $p "dup builtin:liquid-dark"
    Check "a second copy of Liquid Dark gets a free file name" ((Ok $r) -and $r.result.id -eq "user:liquid-dark-copy-2") "id=$($r.result.id)"
    $null = Cmd $p "open user:ocean-copy"
    $null = Cmd $p "delete user:liquid-dark-copy-2"
    Check "deleting a theme removes its file" (-not (Test-Path (Join-Path $themes "liquid-dark-copy-2.json")))

    # rename: Ocean is selected, Ocean Child extends it
    $null = Cmd $p "open user:ocean"
    $null = Cmd $p "use"
    $ping = Send-Control $p "ping"
    Check "use selects the open theme" ($ping.result.selected -eq "user:ocean") "selected=$($ping.result.selected)"
    Clear-Events $p
    $r = Cmd $p "rename Deep Sea"
    Start-Sleep -Milliseconds 1000
    $ev = Events $p
    Check "rename is reported (renamed user:ocean>user:deep-sea)" ($ev -contains "renamed:user:ocean>user:deep-sea") ($ev -join ",")
    Check "the file is renamed with it" ((Test-Path (Join-Path $themes "deep-sea.json")) -and -not (Test-Path (Join-Path $themes "ocean.json")))
    $childText = [IO.File]::ReadAllText((Join-Path $themes "child.json"))
    Check "a dependant's extends is rewritten" ($childText.Contains("user:deep-sea") -and -not $childText.Contains("user:ocean")) ($childText -replace "`n", "|")
    Check "no fallback (the selection moved with the theme)" ((Count-Ev $ev "fallback") -eq 0) ($ev -join ",")
    $ping = Send-Control $p "ping"
    Check "the selection is the renamed theme" ($ping.result.selected -eq "user:deep-sea") "selected=$($ping.result.selected)"
    $lst = Send-Control $p "list"
    $child = @($lst.result.themes | Where-Object { $_.id -eq "user:child" })
    Check "the dependant still loads (not broken)" ($child.Count -eq 1 -and $child[0].status -notlike "Broken*") "status=$($child[0].status)"

    # delete the selected theme: the base is selected first, no fallback
    Clear-Events $p
    $r = Cmd $p "delete user:deep-sea"
    Start-Sleep -Milliseconds 800
    $ev = Events $p
    Check "deleting the selected theme: deleted, and no fallback" ((Count-Ev $ev "deleted") -eq 1 -and (Count-Ev $ev "fallback") -eq 0) ($ev -join ",")
    Check "its file is gone" (-not (Test-Path (Join-Path $themes "deep-sea.json")))
    $ping = Send-Control $p "ping"
    Check "the app moved to the base theme" ($ping.result.selected -eq "builtin:liquid-dark") "selected=$($ping.result.selected)"
    $lst = Send-Control $p "list"
    $child = @($lst.result.themes | Where-Object { $_.id -eq "user:child" })
    Check "the dependant is broken now (the dialog said so)" ($child.Count -eq 1 -and $child[0].status -like "Broken*") "status=$($child[0].status)"

    # ---- 5. the bench (debug: recorded) ----------------------------------------------------------------------------------------
    "==== bench: 100 finished edits of the accent, compose + resolve + apply + publish ===="
    $null = Cmd $p "open user:ocean-copy"
    $r = Cmd $p "bench 100" 60000
    if (Ok $r) { "debug build: p50 $(F $r.result.p50_ms) ms  p95 $(F $r.result.p95_ms) ms  max $(F $r.result.max_ms) ms  (recorded; the release build decides)" }
    Check "bench runs in the debug build" (Ok $r)
    $null = Cmd $p "revert"
} finally {
    Stop-Gallery $p
}

# ---- 6. the bench on the release build (the decision: p95 <= 4 ms) ------------------------------------------------------
"==== bench on the release build ===="
$perfExe = $env:NUK_PERF_EXE
if (-not $perfExe) {
    # the release gallery with the test channel: built into the normal target\release, exe copied to target\gui-test
    try { $rel = Build-TestGallery $Root -Release; if (Test-Path $rel) { $perfExe = $rel } }
    catch { "(the release build failed: no release number)" }
}
if ($perfExe -and (Test-Path $perfExe)) {
    # a fresh scratch folder: the debug run left its own files
    Remove-Item -Recurse -Force $themes -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $themes | Out-Null
    Write-Theme "ocean" $oceanText
    $p = Start-Editor $perfExe "shots-p4-editor-release.log"
    try {
        $r = Cmd $p "dup builtin:liquid-dark"
        $p95 = @(); $p50 = @()
        $null = Cmd $p "bench 100" 60000       # one warm-up
        foreach ($round in 1..5) {
            $r = Cmd $p "bench 100" 60000
            if (Ok $r) { $p95 += $r.result.p95_ms; $p50 += $r.result.p50_ms; "[release] round ${round}: p50 $(F $r.result.p50_ms) ms  p95 $(F $r.result.p95_ms) ms  max $(F $r.result.max_ms) ms" }
        }
        $worst = ($p95 | Measure-Object -Maximum).Maximum
        Check "release bench: p95 of a finished edit <= 4 ms (worst of 5 rounds $(F $worst) ms, mean $(F (($p95 | Measure-Object -Average).Average)) ms)" ($p95.Count -eq 5 -and $worst -le 4.0) "p50 mean $(F (($p50 | Measure-Object -Average).Average)) ms"
    } finally {
        Stop-Gallery $p
    }
} else {
    Check "release bench ran" $false "no release gallery exe"
}

"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
