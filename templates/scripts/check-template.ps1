# check-template.ps1: the proof of the app template (docs/design/phase-5-app-template.md, section 9).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File templates\scripts\check-template.ps1          # S1-S15, no window
#   powershell -NoProfile -ExecutionPolicy Bypass -File templates\scripts\check-template.ps1 -Gui     # G1-G17, quiet, watched
#
# (v2 design, HIG redesign WP6: sidebar + toolbar layout, Settings as three panes, `last-pane` in settings.json; the pictures go to
# docs\design\phase-hig-shots\template-*.png; G16 and G17 are new.)
#
# Static part: generates four samples of the cargo-generate template into target\template-check\ (git-ignored):
#   tpl-full    every service on, dialogs on, theme editor on, kit by path, GPL        (version 1.2.3)
#   tpl-minimal tray, autostart, single instance, dialogs and theme editor all off, kit by path
#   tpl-rf      like tpl-full with the slint-royalty-free licence (the About card shows AboutSlint)
#   tpl-git     like tpl-full with the kit by git + tag (the kit has no remote yet: generated and parsed, never built)
# and builds, lints, tests and measures them. One shared CARGO_TARGET_DIR and CARGO_BUILD_WARNINGS=deny (not RUSTFLAGS) for every
# build, so the dependencies compile once per profile. Opens no window.
#
# GUI part (-Gui): runs the `test-control` builds of the samples quiet (`--quiet --control stdin`), under the focus
# watcher of gallery\scripts\fg-watch.ps1 and the machine-wide GUI lock the gallery scripts use
# (Local\nuk-gallery-gui-run). Never UI Automation, never a focus API, never the cursor, no tray menu, no file dialog.
#
# -OwnerSwitchOk: a foreground change that no process of this run caused (the owner changed window) is noted, not an
# exit-2 failure. Without it any change of the watcher is exit 2, as the spec says.
#
# Exit codes: 0 every check passed, 1 a check failed or threw, 2 the watcher saw a change (stop all GUI runs and report).
param(
    [switch]$Gui,
    [switch]$OwnerSwitchOk
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$Bin = Join-Path $Check "bin"
New-Item -ItemType Directory -Force $Check, $Bin, $Shots, $Scratch | Out-Null
$Template = Join-Path $Root "templates\app"
$KitPath = $Root.Replace("\", "/")
$AppId = "nuk-tpl-check"                                   # the proof's own app id: single instance, %APPDATA% folder, autostart value
$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$ApprKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

function New-Defs([hashtable]$over) {
    $d = [ordered]@{
        display_name = "Template Full"; app_id = "dev.example.tpl-full"; publisher = "Example Co"
        description = "Sample full of the nuk app template"; version = "0.1.0"
        accent = "#2ee6d6"; accent_light = "#077066"; license = "gpl-3.0"
        tray = "true"; autostart = "true"; single_instance = "true"; dialogs = "true"; theme_editor = "true"
        kit_source = "path"; kit_path = $KitPath; kit_git = "https://github.com/NoxLoveYa/native-ui-kit"; kit_tag = "v0.1.0"
    }
    foreach ($k in $over.Keys) { $d[$k] = $over[$k] }
    return $d
}
$Variants = [ordered]@{
    "tpl-full"    = New-Defs @{ display_name = "Template Full"; app_id = "dev.example.tpl-full"; version = "1.2.3" }
    "tpl-minimal" = New-Defs @{ display_name = "Template Minimal"; app_id = "dev.example.tpl-minimal"; description = "Sample minimal of the nuk app template"
                                tray = "false"; autostart = "false"; single_instance = "false"; dialogs = "false"; theme_editor = "false" }
    "tpl-rf"      = New-Defs @{ display_name = "Template RF"; app_id = "dev.example.tpl-rf"; description = "Sample royalty-free of the nuk app template"; license = "slint-royalty-free" }
    "tpl-git"     = New-Defs @{ display_name = "Template Git"; app_id = "dev.example.tpl-git"; description = "Sample git of the nuk app template"; kit_source = "git" }
}
$Built = "tpl-full", "tpl-minimal", "tpl-rf"               # the samples that are built (tpl-git only parses)

# What the proof must leave as it found it: the kit's working tree and lock file (S14).
#
# Scoped to what the proof can touch: the template's files (a content hash, which also sees a file that was already modified)
# and the lock file. Other agents edit the rest of the working tree while a proof runs (a wave runs packages in parallel), so
# the whole `git status` would fail on their edits.
function Get-KitState {
    Push-Location $Root
    try {
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $lines = Get-ChildItem (Join-Path $Root "templates") -Recurse -File -Force | Sort-Object FullName | ForEach-Object {
            "$($_.FullName.Substring($Root.Length)) $((Get-FileHash $_.FullName -Algorithm SHA256).Hash)"
        }
        $status = (& git status --porcelain -- Cargo.toml Cargo.lock templates) -join "`n"
        return [pscustomobject]@{
            Status = $status; Templates = $sha.ComputeHash([Text.Encoding]::UTF8.GetBytes(($lines -join "`n"))) -join ""
            Lock = (Get-FileHash (Join-Path $Root "Cargo.lock") -Algorithm SHA256).Hash
        }
    } finally { Pop-Location }
}
$KitBefore = Get-KitState

function Section([string]$name, [scriptblock]$body) {
    try { & $body } catch { $script:Fail++; Write-Host "FAIL $name threw: $_"; Write-Host ($_.ScriptStackTrace -split "`n" | Select-Object -First 4 | Out-String) }
}

# ======================================================================================================================
# Static part
# ======================================================================================================================

$Timings = [ordered]@{}
$Sizes = [ordered]@{}

function Test-Static {
    # ---- S1 ---------------------------------------------------------------------------------------------------------
    $ver = (& cargo generate --version 2>&1) -join " "
    # 0.26.0 prints "cargo generate-generate 0.26.0": match the version only
    if ($ver -notmatch "generate\S* 0\.26\.\d+") {
        Check "S1 cargo-generate 0.26.x" $false "got '$ver'. Install it once: cargo install cargo-generate --locked --version 0.26.0"
        return
    }
    Check "S1 cargo-generate 0.26.x" $true $ver

    # ---- S2 ---------------------------------------------------------------------------------------------------------
    $sw = [Diagnostics.Stopwatch]::StartNew()
    foreach ($name in $Variants.Keys) {
        $defs = $Variants[$name]
        $dir = Join-Path $Check $name
        if ((Test-Path $dir) -and $dir.StartsWith($Check)) { Remove-Item $dir -Recurse -Force }
        $a = @("generate", "--path", $Template, "--silent", "--vcs", "none", "--no-workspace", "--destination", $Check, "--name", $name)
        foreach ($k in $defs.Keys) {
            if ($k -eq "kit_path" -and $defs["kit_source"] -ne "path") { continue }     # asked only for kit_source = path
            $a += @("--define", "$k=$($defs[$k])")
        }
        $t = [Diagnostics.Stopwatch]::StartNew()
        $code = Invoke-Native "cargo" $a $Root (Join-Path $Scratch "generate-$name.log")
        $Timings["generate $name (s)"] = [math]::Round($t.Elapsed.TotalSeconds, 2)
        Check "S2 generate $name" ($code -eq 0 -and (Test-Path (Join-Path $dir "Cargo.toml"))) ("exit $code, " + (@(Get-ChildItem $dir -Recurse -File).Count) + " files, " + $Timings["generate $name (s)"] + " s")
        if ($code -ne 0) { Get-Content (Join-Path $Scratch "generate-$name.log") -Tail 15 | ForEach-Object { Note $_ } }
    }
    $Timings["generate all (s)"] = [math]::Round($sw.Elapsed.TotalSeconds, 2)
    $full = Join-Path $Check "tpl-full"; $min = Join-Path $Check "tpl-minimal"; $rf = Join-Path $Check "tpl-rf"; $git = Join-Path $Check "tpl-git"
    if (-not ((Test-Path $full) -and (Test-Path $min) -and (Test-Path $rf) -and (Test-Path $git))) { return }

    # ---- S3 ---------------------------------------------------------------------------------------------------------
    $off = "ui/tray.slint", "src/tray.rs", "ui/pages/themes.slint", "ui/assets/tray.png"
    $offFeatures = '"tray"', '"autostart"', '"single-instance"', '"dialogs"', '"theme-edit"'
    $minToml = Get-Content (Join-Path $min "Cargo.toml") -Raw
    $fullToml = Get-Content (Join-Path $full "Cargo.toml") -Raw
    $leftFiles = @($off | Where-Object { Test-Path (Join-Path $min $_) })
    $leftFeat = @($offFeatures | Where-Object { $minToml.Contains($_) })
    Check "S3 minimal has none of the switched-off files and features" ($leftFiles.Count -eq 0 -and $leftFeat.Count -eq 0) ("left files: [$($leftFiles -join ', ')] left features: [$($leftFeat -join ', ')]")
    $missFiles = @($off | Where-Object { -not (Test-Path (Join-Path $full $_)) })
    $missFeat = @($offFeatures | Where-Object { -not $fullToml.Contains($_) })
    Check "S3 full has all of them" ($missFiles.Count -eq 0 -and $missFeat.Count -eq 0) ("missing files: [$($missFiles -join ', ')] missing features: [$($missFeat -join ', ')]")
    # Every sample follows the Windows text size, transparency effects and animation effects: the `system-appearance` feature of
    # nuk-shell and the call that is held for the app's lifetime (`let _appearance = ...`: a bare `_` would drop it at once).
    $noScale = @($full, $min, $rf, $git | Where-Object {
        $t = Get-Content (Join-Path $_ "Cargo.toml") -Raw; $m = Get-Content (Join-Path $_ "src/main.rs") -Raw
        -not ($t -match 'nuk-shell = \{[^\r\n]*"system-appearance"') -or -not ($m -match 'let _appearance = nuk_shell::appearance::follow_system_appearance\(&store\);')
    })
    Check "S3 every sample follows the Windows appearance settings (system-appearance feature, follow_system_appearance held in a binding)" ($noScale.Count -eq 0) ("samples without it: [$(($noScale | ForEach-Object { Split-Path $_ -Leaf }) -join ', ')]")
    # The overlay Sidebar gives the focus back to the TitleBar's toggle when it closes.
    $appSlint = Get-Content (Join-Path $full "ui/app.slint") -Raw
    $toggleId = [regex]::Match($appSlint, 'toggle-focus-id:\s*"([^"]+)"').Groups[1].Value
    $openerId = [regex]::Match($appSlint, 'opener-focus-id:\s*"([^"]+)"').Groups[1].Value
    Check "S3 the overlay Sidebar's opener-focus-id is the TitleBar's toggle-focus-id" ($toggleId -ne "" -and $toggleId -eq $openerId) "toggle-focus-id='$toggleId' opener-focus-id='$openerId'"
    $gitToml = Get-Content (Join-Path $git "Cargo.toml") -Raw
    Check "S3 git has git+tag dependencies and no slint-project.json" ($gitToml -match 'nuk = \{ git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v0\.1\.0"' -and -not (Test-Path (Join-Path $git "slint-project.json"))) ""

    # ---- S4 ---------------------------------------------------------------------------------------------------------
    $bad = @()
    $n = 0
    foreach ($name in $Variants.Keys) {
        $dir = Join-Path $Check $name
        foreach ($f in "ui/assets/app.png", "ui/assets/tray.png", "assets/app.ico", "LICENSE") {
            $src = Join-Path $Template $f
            $dst = Join-Path $dir $f
            if (Test-Path $dst) {
                $n++
                if ((Get-FileHash $src -Algorithm SHA256).Hash -ne (Get-FileHash $dst -Algorithm SHA256).Hash) { $bad += "$name/$f" }
            }
        }
    }
    Check "S4 PNG, ICO and LICENSE byte-equal to the template" ($bad.Count -eq 0 -and $n -ge 12) "$n files compared, different: [$($bad -join ', ')]"
    Check "S4 royalty-free sample has no LICENSE and no license key" (-not (Test-Path (Join-Path $rf "LICENSE")) -and (Get-Content (Join-Path $rf "Cargo.toml") -Raw) -notmatch '(?m)^license\s*=') ""

    # ---- S5 ---------------------------------------------------------------------------------------------------------
    $kitToml = Get-Content (Join-Path $Root "Cargo.toml") -Raw
    $kitPin = if ($kitToml -match '(?m)^slint\s*=\s*\{[^}]*version\s*=\s*"([^"]+)"') { $Matches[1] } else { "?" }
    $pins = foreach ($name in $Variants.Keys) {
        $t = Get-Content (Join-Path (Join-Path $Check $name) "Cargo.toml") -Raw
        if ($t -match '(?m)^slint\s*=\s*\{[^}]*version\s*=\s*"([^"]+)"') { $Matches[1] } else { "?" }
    }
    Check "S5 the slint pin of every sample equals the kit's" (($pins | Where-Object { $_ -ne $kitPin }).Count -eq 0 -and $kitPin -eq "=1.19.1") "kit $kitPin, samples: $($pins -join ' ')"

    # ---- S6 ---------------------------------------------------------------------------------------------------------
    $left = @()
    foreach ($name in $Variants.Keys) {
        $dir = Join-Path $Check $name
        Get-ChildItem $dir -Recurse -File -Force | Where-Object { $_.Extension -notin ".png", ".ico" -and $_.Name -ne "Cargo.lock" -and $_.FullName -notmatch '\\target\\' } | ForEach-Object {
            $hits = Select-String -Path $_.FullName -Pattern '\{\{|\{%|\{#' -List
            if ($hits) { $left += "$name/$($_.FullName.Substring($dir.Length + 1)):$($hits.LineNumber)" }
        }
    }
    Check "S6 no Liquid tag left in any generated text file" ($left.Count -eq 0) ($left -join ", ")

    # ---- S12 --------------------------------------------------------------------------------------------------------
    $metaLog = Join-Path $Scratch "metadata-git.json"
    $code = Invoke-Native "cargo" @("metadata", "--no-deps", "--format-version", "1", "--manifest-path", (Join-Path $git "Cargo.toml")) $Root $metaLog
    $ok = $false; $detail = "exit $code"
    if ($code -eq 0) {
        $m = Get-Content $metaLog -Raw | ConvertFrom-Json
        $pkg = $m.packages | Select-Object -First 1
        $nuk = $pkg.dependencies | Where-Object { $_.name -eq "nuk" }
        $ok = ($pkg.name -eq "tpl-git") -and ($nuk.source -like "git+https://github.com/NoxLoveYa/native-ui-kit*")
        $detail = "package $($pkg.name), nuk source $($nuk.source), dependencies: $(($pkg.dependencies | ForEach-Object { $_.name }) -join ' ')"
    }
    Check "S12 git variant: cargo metadata --no-deps parses it" $ok $detail

    # ---- the lock files (S7, first half) --------------------------------------------------------------------------------
    foreach ($name in $Built) { Copy-Item (Join-Path $Root "Cargo.lock") (Join-Path (Join-Path $Check $name) "Cargo.lock") -Force }

    # ---- S8, S9, S10, S11 -------------------------------------------------------------------------------------------------
    $coldTarget = -not (Test-Path (Join-Path $CheckTarget "debug"))
    foreach ($name in $Built) {
        $dir = Join-Path $Check $name
        $t = [Diagnostics.Stopwatch]::StartNew()
        $code = Invoke-Cargo $dir @("build") "$name-build.log"
        $Timings["build $name debug$(if ($coldTarget -and $name -eq 'tpl-full') { ' (cold target dir)' } else { '' }) (s)"] = [math]::Round($t.Elapsed.TotalSeconds, 1)
        Check "S8 $name cargo build (warnings denied)" ($code -eq 0) "$($Timings.Keys | Select-Object -Last 1) = $($Timings[($Timings.Keys | Select-Object -Last 1)])"
        $t.Restart()
        $code = Invoke-Cargo $dir @("build", "--features", "test-control") "$name-build-tc.log"
        $Timings["build $name debug test-control (s)"] = [math]::Round($t.Elapsed.TotalSeconds, 1)
        Check "S8 $name cargo build --features test-control (warnings denied)" ($code -eq 0) "$($Timings["build $name debug test-control (s)"]) s"
        if ($name -eq "tpl-full" -and $code -eq 0) {
            $t.Restart()
            [void](Invoke-Cargo $dir @("build", "--features", "test-control") "$name-build-noop.log")
            $Timings["build $name debug no-op rebuild (s)"] = [math]::Round($t.Elapsed.TotalSeconds, 2)
        }
    }
    foreach ($name in $Built) {
        $dir = Join-Path $Check $name
        $t = [Diagnostics.Stopwatch]::StartNew()
        $code = Invoke-Cargo $dir @("clippy", "--all-targets", "--features", "test-control", "--", "-D", "warnings") "$name-clippy.log"
        $Timings["clippy $name (s)"] = [math]::Round($t.Elapsed.TotalSeconds, 1)
        Check "S9 $name cargo clippy --all-targets --features test-control, warnings denied" ($code -eq 0) "$($Timings["clippy $name (s)"]) s"
    }
    $tNames = "brand_themes_pass_contrast", "app_token_files_match_the_struct", "settings_round_trip", "arguments", "app_id_is_valid"
    foreach ($name in $Built) {
        $dir = Join-Path $Check $name
        $t = [Diagnostics.Stopwatch]::StartNew()
        $code = Invoke-Cargo $dir @("test") "$name-test.log"
        $Timings["test $name (s)"] = [math]::Round($t.Elapsed.TotalSeconds, 1)
        $text = Get-Content (Join-Path $Scratch "$name-test.log") -Raw
        $passed = ([regex]::Matches($text, 'test (\S+) \.\.\. ok') | ForEach-Object { $_.Groups[1].Value })
        $missing = @($tNames | Where-Object { $n = $_; -not ($passed | Where-Object { $_ -eq $n -or $_.EndsWith("::$n") }) })
        $summary = ([regex]::Matches($text, 'test result: (\w+)\. (\d+) passed; (\d+) failed') | ForEach-Object { "$($_.Groups[1].Value) $($_.Groups[2].Value) passed $($_.Groups[3].Value) failed" }) -join "; "
        Check "S10 $name cargo test (T1-T5)" ($code -eq 0 -and $missing.Count -eq 0) "$summary; missing: [$($missing -join ', ')]; passed: $($passed -join ' ')"
    }
    # the test-control build's own tests (the same file with the feature on)
    $code = Invoke-Cargo (Join-Path $Check "tpl-full") @("test", "--features", "test-control") "tpl-full-test-tc.log"
    Check "S10 tpl-full cargo test --features test-control" ($code -eq 0) ""

    foreach ($name in $Built) {
        $dir = Join-Path $Check $name
        $t = [Diagnostics.Stopwatch]::StartNew()
        $code = Invoke-Cargo $dir @("build", "--release") "$name-release.log"
        $Timings["build $name release (s)"] = [math]::Round($t.Elapsed.TotalSeconds, 1)
        $exe = Join-Path $CheckTarget "release\$name.exe"
        $okExe = ($code -eq 0) -and (Test-Path $exe)
        if ($okExe) { Copy-Item $exe (Join-Path $Bin "$name.exe") -Force; $Sizes[$name] = (Get-Item $exe).Length }
        $mib = if ($okExe) { [math]::Round($Sizes[$name] / 1MB, 2) } else { 0 }
        Check "S11 $name cargo build --release" $okExe "$mib MiB ($($Sizes[$name]) bytes), $($Timings["build $name release (s)"]) s"
        $limit = if ($name -eq "tpl-minimal") { 27 } else { 32 }
        if ($okExe -and $mib -gt $limit) { Note "NOTE $name is over $limit MiB: explain it in the notes (not a failure)" }
    }
    $t = [Diagnostics.Stopwatch]::StartNew()
    $code = Invoke-Cargo (Join-Path $Check "tpl-full") @("build", "--release", "--features", "test-control") "tpl-full-release-tc.log"
    $Timings["build tpl-full release test-control (s)"] = [math]::Round($t.Elapsed.TotalSeconds, 1)
    $exe = Join-Path $CheckTarget "release\tpl-full.exe"
    if ($code -eq 0) { Copy-Item $exe (Join-Path $Bin "tpl-full-tc.exe") -Force; $Sizes["tpl-full test-control"] = (Get-Item $exe).Length }
    Check "S11 tpl-full cargo build --release --features test-control" ($code -eq 0) "$([math]::Round($Sizes['tpl-full test-control'] / 1MB, 2)) MiB, $($Timings['build tpl-full release test-control (s)']) s"

    # ---- S7 (second half): the dependency versions after the build -----------------------------------------------------
    $kitLock = Read-LockVersions (Join-Path $Root "Cargo.lock")
    foreach ($name in $Built) {
        $lock = Read-LockVersions (Join-Path (Join-Path $Check $name) "Cargo.lock")
        $rows = @()
        $allOk = $true
        foreach ($pkg in "slint", "wgpu", "winit", "windows") {
            $a = @($lock[$pkg]); $b = @($kitLock[$pkg])
            $same = $a.Count -gt 0 -and (@($a | Where-Object { $b -notcontains $_ }).Count -eq 0)
            if (-not $same) { $allOk = $false }
            $rows += "$pkg $($a -join '/') (kit $($b -join '/'))"
        }
        Check "S7 $name lock: slint, wgpu, winit, windows versions are the kit's" $allOk ($rows -join "; ")
        $added = @($lock.Keys | Where-Object { -not $kitLock.ContainsKey($_) })
        Note "$name adds to the kit's lock: $($added -join ', ')"
    }

    # ---- S15: the exe's icon and version info --------------------------------------------------------------------------------
    Test-ExeResources
}

# The release exe of tpl-full and tpl-rf carry the icon and the version info the placeholders gave.
function Test-ExeResources {
    Add-Type -AssemblyName System.Drawing
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class PeRes
{
    delegate bool EnumNameProc(IntPtr m, IntPtr type, IntPtr name, IntPtr param);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr LoadLibraryExW(string f, IntPtr h, uint flags);
    [DllImport("kernel32.dll")] static extern bool FreeLibrary(IntPtr h);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool EnumResourceNamesW(IntPtr m, IntPtr type, EnumNameProc p, IntPtr param);
    // Names of the resources of one type (RT_GROUP_ICON = 14, RT_ICON = 3), read as data: nothing of the exe runs.
    public static int Count(string path, int type)
    {
        IntPtr h = LoadLibraryExW(path, IntPtr.Zero, 0x2);   // LOAD_LIBRARY_AS_DATAFILE
        if (h == IntPtr.Zero) return -1;
        int n = 0;
        EnumResourceNamesW(h, new IntPtr(type), (m, t, name, p) => { n++; return true; }, IntPtr.Zero);
        FreeLibrary(h);
        return n;
    }
}
"@ -ErrorAction SilentlyContinue
    foreach ($name in "tpl-full", "tpl-rf", "tpl-minimal") {
        $exe = Join-Path $Bin "$name.exe"
        if (-not (Test-Path $exe)) { Check "S15 $name exe has its icon and version info" $false "no release exe"; continue }
        $d = $Variants[$name]
        $v = (Get-Item $exe).VersionInfo
        $expect = [ordered]@{
            ProductName = $d.display_name; FileDescription = $d.display_name; CompanyName = $d.publisher; Comments = $d.description
            OriginalFilename = "$name.exe"; InternalName = $name
        }
        $wrong = @()
        foreach ($k in $expect.Keys) { if ($v.$k -ne $expect[$k]) { $wrong += "$k='$($v.$k)' (wanted '$($expect[$k])')" } }
        if (-not $v.FileVersion.StartsWith($d.version)) { $wrong += "FileVersion='$($v.FileVersion)'" }
        if (-not $v.ProductVersion.StartsWith($d.version)) { $wrong += "ProductVersion='$($v.ProductVersion)'" }
        if ($v.LegalCopyright -notlike "Copyright (C) * $($d.publisher)") { $wrong += "LegalCopyright='$($v.LegalCopyright)'" }
        $groups = [PeRes]::Count($exe, 14); $icons = [PeRes]::Count($exe, 3)
        $png = Join-Path $Shots "template-icon-$name.png"
        $ico = [System.Drawing.Icon]::ExtractAssociatedIcon($exe)
        $bmp = $ico.ToBitmap()
        $big = New-Object System.Drawing.Bitmap ($bmp.Width * 8), ($bmp.Height * 8)
        $g = [System.Drawing.Graphics]::FromImage($big)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
        $g.DrawImage($bmp, 0, 0, $big.Width, $big.Height)
        $g.Dispose()
        $big.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
        $colours = New-Object System.Collections.Generic.HashSet[int]
        for ($x = 0; $x -lt $bmp.Width; $x++) { for ($y = 0; $y -lt $bmp.Height; $y++) { [void]$colours.Add($bmp.GetPixel($x, $y).ToArgb()) } }
        $bmp.Dispose(); $big.Dispose(); $ico.Dispose()
        Check "S15 $name exe version info matches the placeholders" ($wrong.Count -eq 0) ("ProductName='$($v.ProductName)' FileDescription='$($v.FileDescription)' CompanyName='$($v.CompanyName)' FileVersion='$($v.FileVersion)' ProductVersion='$($v.ProductVersion)' LegalCopyright='$($v.LegalCopyright)' OriginalFilename='$($v.OriginalFilename)' Comments='$($v.Comments)'; wrong: [$($wrong -join '; ')]")
        Check "S15 $name exe has an icon resource" ($groups -ge 1 -and $icons -ge 1 -and $colours.Count -gt 8) "RT_GROUP_ICON $groups, RT_ICON $icons, $($colours.Count) colours in the extracted icon, picture: $png"
    }
}

# ======================================================================================================================
# GUI part
# ======================================================================================================================

function Reset-AppData {
    $dir = Join-Path $env:APPDATA $AppId
    if ((Split-Path -Leaf $dir) -eq $AppId -and (Test-Path $dir)) { Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}
$ThemesDir = Join-Path $Scratch "themes"
function Reset-ThemesDir {
    if ($ThemesDir.StartsWith($Scratch) -and (Test-Path $ThemesDir)) { Remove-Item $ThemesDir -Recurse -Force -ErrorAction SilentlyContinue }
    New-Item -ItemType Directory -Force $ThemesDir | Out-Null
}

# One quiet run of one exe: fresh %APPDATA% folder and theme folder unless -KeepData; $Body gets ($p, $log).
function Invoke-Run([string]$ExePath, [string]$Tag, [scriptblock]$Body, [string[]]$Extra = @(), [switch]$KeepData) {
    if (-not $KeepData) { Reset-AppData; Reset-ThemesDir }
    $log = Join-Path $Scratch "$Tag.log"
    $p = Start-App $ExePath $log $AppId $ThemesDir $Extra
    try { & $Body $p $log } finally { Stop-App $p }
}

# G1 (also used by G12 and G13): the window is up, quiet, and the focus did not move.
function Test-Start([string]$Id, $p, [string]$log, [string]$Title) {
    $shown = Wait-Log $log { $_.ev -eq "quiet-shown" } 15000
    $startupMs = if ($shown) { $shown.t - $script:T0 } else { -1 }
    Check "$Id quiet-shown, foreground pid unchanged" ($null -ne $shown -and $shown.fg_pid_before -eq $shown.fg_pid_after) "fg_pid_before=$($shown.fg_pid_before) fg_pid_after=$($shown.fg_pid_after)"
    $h = Wait-MainWindow 3000
    if ($h -eq [IntPtr]::Zero) { Check "$Id the window exists" $false "no hwnd in quiet-shown"; return [IntPtr]::Zero }
    $ex = [W]::ExStyle($h)
    Check "$Id WS_EX_NOACTIVATE and WS_EX_TOOLWINDOW set, window titled '$Title', not foreground" ((($ex -band 0x08000000) -ne 0) -and (($ex -band 0x80) -ne 0) -and ([W]::Title($h) -eq $Title) -and -not [W]::IsForeground($h)) ("ex_style=0x{0:x} title='{1}'" -f $ex, [W]::Title($h))
    $script:LastStartupMs = $startupMs
    return $h
}

# G4 (also used by G12 and G13): the switch to Liquid Light applies in <= 100 ms, the DWM mode flips, the page repaints.
function Test-ThemeSwitch([string]$Id, $p, [string]$log, [IntPtr]$h, [string]$backTo) {
    $before = Send-Control $p "pixel 20 300"
    $r = Send-Control $p "theme builtin:liquid-light"
    $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "builtin:liquid-light" } 3000
    Check "$Id switch to Liquid Light applies in <= 100 ms" ($r.ok -and $null -ne $ev -and $ev.ms -le 100) ("{0:N2} ms in the store, apply_ms of the command {1:N2}" -f $ev.ms, $r.result.apply_ms)
    Start-Sleep -Milliseconds 700
    $after = Send-Control $p "pixel 20 300"
    $delta = [math]::Abs($before.result.r - $after.result.r) + [math]::Abs($before.result.g - $after.result.g) + [math]::Abs($before.result.b - $after.result.b)
    Check "$Id DWM dark attribute is 0 and the page pixel changed" (([W]::DwmInt($h, 20) -eq 0) -and $delta -gt 60) "attr20=$([W]::DwmInt($h, 20)) pixel $($before.result.hex) -> $($after.result.hex)"
    $mark = Now-Ms
    [void](Send-Control $p "theme $backTo")
    $ev2 = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq $backTo -and $_.t -ge $mark } 3000
    Start-Sleep -Milliseconds 400
    Check "$Id switch back applies, DWM dark attribute is 1 again" ($null -ne $ev2 -and [W]::DwmInt($h, 20) -eq 1) ("{0:N2} ms, attr20=$([W]::DwmInt($h, 20))" -f $ev2.ms)
}

function Get-Foreground-Verdict([string]$csv) {
    $rows = Import-Csv $csv
    $ours = @($rows | Where-Object { $script:AppPids -contains [int]$_.fg_pid })
    return $ours.Count
}

function Test-Gui {
    foreach ($name in $Built) { if (-not (Test-Path (Join-Path (Join-Path $Check $name) "Cargo.toml"))) { throw "no sample $name in ${Check}: run the static part first (check-template.ps1 without -Gui)" } }
    # ---- the builds the runs need (incremental: a no-op when the static part just built them), outside the lock ------------
    foreach ($name in $Built) {
        $code = Invoke-Cargo (Join-Path $Check $name) @("build", "--features", "test-control") "$name-build-tc.log"
        if ($code -ne 0) { throw "building the test-control debug build of $name failed" }
    }
    $code = Invoke-Cargo (Join-Path $Check "tpl-full") @("build", "--release", "--features", "test-control") "tpl-full-release-tc.log"
    if ($code -ne 0) { throw "building the test-control release build of tpl-full failed" }
    Copy-Item (Join-Path $CheckTarget "release\tpl-full.exe") (Join-Path $Bin "tpl-full-tc.exe") -Force
    $Exes = @{
        full = Join-Path $CheckTarget "debug\tpl-full.exe"; minimal = Join-Path $CheckTarget "debug\tpl-minimal.exe"
        rf = Join-Path $CheckTarget "debug\tpl-rf.exe"; release = Join-Path $Bin "tpl-full-tc.exe"
    }

    # ---- the lock and the watcher (run-watched.ps1's pattern) -----------------------------------------------------------------
    $gui = New-Object System.Threading.Mutex($false, "Local\nuk-gallery-gui-run")
    "check-template: waiting for the GUI-run lock..."
    try { [void]$gui.WaitOne() } catch [System.Threading.AbandonedMutexException] { }
    $csv = Join-Path $Scratch "fg-check-template.csv"
    $stop = Join-Path $Scratch "fg-check-template.stop"
    Remove-Item $stop -ErrorAction SilentlyContinue
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = (Get-Process -Id $PID).Path
    $psi.Arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $Root 'gallery\scripts\fg-watch.ps1')`" -OutFile `"$csv`" -StopFile `"$stop`""
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $watcher = [System.Diagnostics.Process]::Start($psi)
    Start-Sleep -Milliseconds 1500    # a few rows before the first app starts
    $wExit = 0
    $watchText = ""
    try {
        Run-GuiChecks $Exes
    } finally {
        Start-Sleep -Milliseconds 500
        New-Item -ItemType File -Force $stop | Out-Null
        if (-not $watcher.WaitForExit(8000)) { Stop-Process -Id $watcher.Id -Force -ErrorAction SilentlyContinue }
        $watchText = $watcher.StandardOutput.ReadToEnd()
        $wExit = $watcher.ExitCode
        $gui.ReleaseMutex()
    }
    # ---- G14 --------------------------------------------------------------------------------------------------------------------
    "---- fg-watch ----"
    $watchText
    $ours = Get-Foreground-Verdict $csv
    Note "watcher csv: $csv; rows with the foreground in a process of this run: $ours (processes: $($script:AppPids -join ', '))"
    $script:WatcherBad = $false
    if ($wExit -eq 0) {
        Check "G14 watcher: 0 foreground-pid changes, 0 cursor-clip changes" $true "exit 0"
    } elseif ($ours -eq 0 -and $OwnerSwitchOk) {
        Write-Host "NOTE G14 the watcher saw a change that no process of this run caused (the owner changed window); -OwnerSwitchOk: continued"
    } else {
        Check "G14 watcher: 0 foreground-pid changes, 0 cursor-clip changes" $false "exit $wExit; the foreground was in a process of this run in $ours rows. If the app log's quiet-shown fg_pid_before/after are equal, the owner switched windows: rerun with -OwnerSwitchOk. Otherwise stop all GUI runs and report"
        $script:WatcherBad = $true
    }
}

function Run-GuiChecks($Exes) {
    $dFull = "Template Full"; $dRf = "Template RF"; $dMin = "Template Minimal"
    # Pre-state of the registry value G7 uses.
    $preRun = Get-RegValue $RunKey $AppId
    $preAppr = Get-RegValue $ApprKey $AppId
    Reset-AppData

    # ---- G1, G3, G4, G9, G5, G6, G10: one run of the debug test-control build of tpl-full --------------------------------------
    Section "run A" { Invoke-Run $Exes.full "A" {
        param($p, $log)
        $h = Test-Start "G1" $p $log $dFull
        Note "startup (debug, process start to quiet-shown): $script:LastStartupMs ms"
        $r = Send-Control $p "ping"
        Check "G1 ping: page home, not visible-less, quiet, app id of the run" ($r.ok -and $r.result.page -eq "home" -and $r.result.quiet -eq $true -and $r.result.app_id -eq $AppId -and $r.result.tray -eq $false) ($r.result | ConvertTo-Json -Compress)

        # G3: the app's own dark theme is the default
        $r = Send-Control $p "ping"
        Check "G3 default theme is builtin:tpl-full-dark" ($r.result.theme -eq "builtin:tpl-full-dark") $r.result.theme
        $r = Send-Control $p "theme builtin:tpl-full-dark"
        Check "G3 the accent is the accent placeholder (#2ee6d6); DWM dark mode is 1" ($r.ok -and $r.result.accent.ToLower().StartsWith("#2ee6d6") -and [W]::DwmInt($h, 20) -eq 1) "accent=$($r.result.accent) attr20=$([W]::DwmInt($h, 20))"
        $r = Send-Control $p "themes"
        $ids = @($r.result | ForEach-Object { $_.id })
        Check "G3 the picker lists Liquid Dark, Liquid Light and the app's two themes" (($ids -contains "builtin:liquid-dark") -and ($ids -contains "builtin:liquid-light") -and ($ids -contains "builtin:tpl-full-dark") -and ($ids -contains "builtin:tpl-full-light")) ($ids -join ", ")

        # G4
        Test-ThemeSwitch "G4" $p $log $h "builtin:tpl-full-dark"

        # G9: a second launch forwards its arguments and ends
        $psi = New-HiddenProcessInfo $Exes.full @("--quiet", "--app-id", $AppId, "--page", "settings") @{ NUK_QUIET = "1" }
        $p2 = [System.Diagnostics.Process]::Start($psi)
        $script:AppPids += $p2.Id
        $exited = $p2.WaitForExit(3000)
        if (-not $exited) { Stop-Process -Id $p2.Id -Force -ErrorAction SilentlyContinue }
        Check "G9 the second launch exits within 3 s with code 0" ($exited -and $p2.ExitCode -eq 0) "exited=$exited code=$(if ($exited) { $p2.ExitCode })"
        $act = Wait-Log $log { $_.ev -eq "activation" } 3000
        $sup = Wait-Log $log { $_.ev -eq "bring-to-front-suppressed" -and $_.why -eq "activation" } 3000
        Check "G9 the first instance logs activation (--page settings) and bring-to-front-suppressed" ($null -ne $act -and ($act.args -join " ") -match "settings" -and $null -ne $sup) ("args=" + ($act.args -join " "))
        Start-Sleep -Milliseconds 300
        $r = Send-Control $p "ping"
        Check "G9 ping: page is settings; the window did not come to the front" ($r.result.page -eq "settings" -and -not [W]::IsForeground($h)) "page=$($r.result.page)"
        [void](Send-Control $p "page home")

        # G5: theme files
        $t0 = Now-Ms
        Copy-Item (Join-Path $Root "gallery\themes-sample\ocean.json") $ThemesDir
        $lc = Wait-Log $log { $_.ev -eq "list-changed" -and $_.t -ge $t0 -and ($_.themes | Where-Object { $_.id -eq "user:ocean" }) } 2000
        $ms = if ($lc) { $lc.t - $t0 } else { -1 }
        $oc = $lc.themes | Where-Object { $_.id -eq "user:ocean" }
        Check "G5 ocean.json is listed within 2 s (ListOnly: not selected)" ($null -ne $lc -and $oc.status -ne "Broken(1)") "$ms ms; status $($oc.status) (the gallery's file carries its own app.stripe-a token, which this app does not know: a warning)"
        Start-Sleep -Milliseconds 500
        $r = Send-Control $p "ping"
        $appliedOcean = Read-Log | Where-Object { $_.ev -eq "applied" -and $_.id -eq "user:ocean" }
        Check "G5 ocean is not selected by the drop" ($r.result.theme -eq "builtin:tpl-full-dark" -and -not $appliedOcean) "selected $($r.result.theme)"
        $r = Send-Control $p "theme user:ocean"
        $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "user:ocean" } 3000
        Check "G5 theme user:ocean applies (accent #3aa0ff)" ($r.ok -and $null -ne $ev -and $r.result.accent.ToLower().StartsWith("#3aa0ff")) "accent=$($r.result.accent)"
        $t0 = Now-Ms
        $file = Join-Path $ThemesDir "ocean.json"
        (Get-Content $file -Raw).Replace("#3aa0ff", "#ff8a3a") | Set-Content $file -NoNewline
        $ev = Wait-Log $log { $_.ev -eq "applied" -and $_.id -eq "user:ocean" -and $_.t -ge $t0 } 2000
        Check "G5 an edit of the selected file applies live within 2 s" ($null -ne $ev) $(if ($ev) { "$($ev.t - $t0) ms from the save" } else { "no applied line" })
        $t0 = Now-Ms
        Copy-Item (Join-Path $Root "gallery\themes-sample\broken.json") $ThemesDir
        $lc = Wait-Log $log { $_.ev -eq "list-changed" -and $_.t -ge $t0 -and ($_.themes | Where-Object { $_.id -eq "user:broken" -and $_.status -eq "Warnings(3)" }) } 3000
        Check "G5 broken.json is listed with Warnings(3)" ($null -ne $lc) $(if ($lc) { "$($lc.t - $t0) ms" } else { "not listed" })
        [void](Send-Control $p "theme builtin:tpl-full-dark")

        # G6: window material
        $r = Send-Control $p "material none"
        $s = Send-Control $p "settings"
        $json = if ($s.ok) { $s.result.text | ConvertFrom-Json } else { $null }
        Check "G6 material none: settings.json says none, the store resolves no backdrop" ($r.ok -and $r.result.backdrop -eq "None" -and $json.'window-material' -eq "none") "backdrop=$($r.result.backdrop) settings=$($s.result.text -replace '\s+', ' ')"
        $r = Send-Control $p "material theme"
        Check "G6 material theme: back to Mica" ($r.ok -and $r.result.backdrop -eq "Mica") "backdrop=$($r.result.backdrop)"

        # G10: the editor
        [void](Send-Control $p "page settings")
        $r = Send-Control $p "page themes"
        Check "G10 page themes opens the editor page" ($r.ok -and $r.result.page -eq "themes") ""
        $before = @(Get-ChildItem $ThemesDir -Filter *.json | ForEach-Object { $_.Name })
        $r = Send-Control $p "editor dup builtin:tpl-full-dark"
        $newId = $r.result.id
        Check "G10 editor dup opens an editable copy" ($r.ok -and $newId -like "user:*" -and $r.result.state.editable -eq $true) ($r.result | ConvertTo-Json -Compress -Depth 4)
        $r2 = Send-Control $p "editor set kit.accent #3aa0ff"
        Check "G10 editor set kit.accent makes the draft dirty" ($r2.ok -and $r2.result.dirty -eq $true) ($r2.result | ConvertTo-Json -Compress)
        $r3 = Send-Control $p "editor save"
        Check "G10 editor save succeeds" ($r3.ok -and $r3.result.dirty -eq $false) ($r3.result | ConvertTo-Json -Compress)
        $new = @(Get-ChildItem $ThemesDir -Filter *.json | ForEach-Object { $_.Name } | Where-Object { $before -notcontains $_ })
        $copyText = if ($new.Count -eq 1) { Get-Content (Join-Path $ThemesDir $new[0]) -Raw } else { "" }
        $cj = if ($copyText) { $copyText | ConvertFrom-Json } else { $null }
        $kitKeys = @(if ($cj -and $cj.kit) { $cj.kit.PSObject.Properties.Name })
        Check "G10 the copy is one new file: extends builtin:tpl-full-dark, kit has the one key accent = #3aa0ff" ($new.Count -eq 1 -and $cj.extends -eq "builtin:tpl-full-dark" -and $kitKeys.Count -eq 1 -and $kitKeys[0] -eq "accent" -and $cj.kit.accent -ieq "#3aa0ff") ("file(s): $($new -join ', '); " + ($copyText -replace '\s+', ' '))
        $mark = Now-Ms
        $r = Send-Control $p "page settings"
        Start-Sleep -Milliseconds 500
        $st = Send-Control $p "editor state"
        $ping = Send-Control $p "ping"
        # `state.preview` is the editor's toggle (it stays on); that the preview is over shows in the store: the draft is
        # closed (no open theme) and the store applied the selection again.
        $ended = @(Read-Log | Where-Object { $_.ev -eq "applied" -and $_.t -ge $mark -and $_.id -eq "builtin:tpl-full-dark" })
        Check "G10 page settings: the editor's draft is closed, the live preview ended (the store applied the selection again)" ($r.result.page -eq "settings" -and $st.result.open -eq "" -and $ended.Count -ge 1 -and $ping.result.theme -eq "builtin:tpl-full-dark") "open='$($st.result.open)' applied-of-the-selection lines=$($ended.Count) theme=$($ping.result.theme)"
    } }

    # ---- G2: the tray icon (an icon in the notification area for a moment; never clicked) -------------------------------------------
    Section "G2" { Invoke-Run $Exes.full "G2" {
        param($p, $log)
        $h = Test-Start "G2" $p $log $dFull
        $ev = Wait-Log $log { $_.ev -eq "tray-shown" } 5000
        Check "G2 --quiet-tray: tray-shown ok" ($null -ne $ev -and $ev.ok -eq $true) ($ev | ConvertTo-Json -Compress)
        $r = Send-Control $p "ping"
        Check "G2 ping: tray true" ($r.result.tray -eq $true) ""
    } @("--quiet-tray") }

    # ---- G7: autostart -----------------------------------------------------------------------------------------------------------------
    Section "G7" {
        if ($null -ne $preRun -or $null -ne $preAppr) {
            Write-Host "SKIP G7 a Run or StartupApproved value '$AppId' already exists; not touching it"
        } else {
            try {
                Invoke-Run $Exes.full "G7" {
                    param($p, $log)
                    $r = Send-Control $p "autostart query"
                    Check "G7 query before: off, no Run value" ($r.ok -and $r.result.enabled -eq $false -and $null -eq (Get-RegValue $RunKey $AppId)) ($r.result | ConvertTo-Json -Compress)
                    $r = Send-Control $p "autostart on"
                    $v = Get-RegValue $RunKey $AppId
                    Check "G7 on: Run value is `"<exe>`" --background" ($r.ok -and $r.result.enabled -eq $true -and $v -ieq ('"' + $Exes.full + '" --background')) "value=$v"
                    $r = Send-Control $p "autostart query"
                    Check "G7 query: enabled, not stale, named by the test id" ($r.result.enabled -eq $true -and $r.result.stale -eq $false -and $r.result.name -eq $AppId) ($r.result | ConvertTo-Json -Compress)
                    $r = Send-Control $p "autostart off"
                    Check "G7 off: no Run value and no StartupApproved value" ($r.ok -and $r.result.enabled -eq $false -and $null -eq (Get-RegValue $RunKey $AppId) -and $null -eq (Get-RegValue $ApprKey $AppId)) "run=$(Get-RegValue $RunKey $AppId) approved=$(Get-RegValue $ApprKey $AppId)"
                }
            } finally {
                # anything the run created and left is removed, and reported as a failure
                $leftRun = Get-RegValue $RunKey $AppId; $leftAppr = Get-RegValue $ApprKey $AppId
                if ($null -ne $leftRun -or $null -ne $leftAppr) {
                    Check "G7 nothing left behind" $false "Run=$leftRun StartupApproved present=$($null -ne $leftAppr)"
                    Remove-ItemProperty -Path $RunKey -Name $AppId -ErrorAction SilentlyContinue
                    Remove-ItemProperty -Path $ApprKey -Name $AppId -ErrorAction SilentlyContinue
                }
            }
        }
    }

    # ---- G8: close to tray, both ways ---------------------------------------------------------------------------------------------------
    Section "G8a" { Invoke-Run $Exes.full "G8a" {
        param($p, $log)
        $h = Test-Start "G8" $p $log $dFull
        $r = Send-Control $p "close-to-tray on"
        $r = Send-Control $p "close"
        Start-Sleep -Milliseconds 700
        $ping = Send-Control $p "ping"
        Check "G8 close-to-tray on, close: process alive, window hidden" (-not $p.HasExited -and $ping.ok -and $ping.result.visible -eq $false -and -not [W]::IsWindowVisible($h)) "alive=$(-not $p.HasExited) visible(slint)=$($ping.result.visible) visible(win32)=$([W]::IsWindowVisible($h))"
        [void](Send-Control $p "quit")
        $exited = $p.WaitForExit(4000)
        Check "G8 quit ends the process with code 0" ($exited -and $p.ExitCode -eq 0) "exited=$exited code=$(if ($exited) { $p.ExitCode })"
    } }
    Section "G8b" { Invoke-Run $Exes.full "G8b" {
        param($p, $log)
        $h = Test-Start "G8b" $p $log $dFull
        [void](Send-Control $p "close-to-tray off")
        $mark = Now-Ms
        [void](Send-Control $p "close")
        $exited = $p.WaitForExit(3000)
        Check "G8 close-to-tray off, close: the process exits within 3 s" $exited "exited=$exited code=$(if ($exited) { $p.ExitCode })"
    } -KeepData }

    # ---- G16: last-pane (T3 extended): the Settings pane is remembered in settings.json across starts ------------------------------------------
    Section "G16a" { Invoke-Run $Exes.full "G16a" {
        param($p, $log)
        $h = Test-Start "G16" $p $log $dFull
        $r = Send-Control $p "ping"
        Check "G16 first start: the Settings pane is General (the first)" ($r.ok -and $r.result.pane -eq "general") ($r.result | ConvertTo-Json -Compress)
        $r = Send-Control $p "pane appearance"
        $s = Send-Control $p "settings"
        $json = if ($s -and $s.ok) { $s.result.text | ConvertFrom-Json } else { $null }
        Check "G16 pane appearance: the answer says appearance and settings.json has last-pane appearance" ($r.ok -and $r.result.pane -eq "appearance" -and $json.'last-pane' -eq "appearance") "settings=$($s.result.text -replace '\s+', ' ')"
        $r = Send-Control $p "pane advanced"
        $ping = Send-Control $p "ping"
        Check "G16 an unknown pane is refused and the pane stays Appearance" ($r -and -not $r.ok -and $ping.result.pane -eq "appearance") "error=$($r.error) pane=$($ping.result.pane)"
        $r = Send-Control $p "notices open"
        $r2 = Send-Control $p "notices close"
        Check "G17 notices open and close answer (the licences Sheet follows AppState.notices-open)" ($r.ok -and $r.result.open -eq $true -and $r2.ok -and $r2.result.open -eq $false) "open=$($r.result.open) close=$($r2.result.open)"
    } }
    Section "G16b" { Invoke-Run $Exes.full "G16b" {
        param($p, $log)
        $h = Test-Start "G16b" $p $log $dFull
        $r = Send-Control $p "ping"
        Check "G16 second start: the pane is the one left open (Appearance)" ($r.ok -and $r.result.pane -eq "appearance") ($r.result | ConvertTo-Json -Compress)
        [void](Send-Control $p "pane about")
        $s = Send-Control $p "settings"
        $json = if ($s -and $s.ok) { $s.result.text | ConvertFrom-Json } else { $null }
        Check "G16 pane about is saved as last-pane about; the other settings keep their keys" ($json.'last-pane' -eq "about" -and $json.version -eq 1 -and $json.'window-material' -eq "theme" -and $json.'close-to-tray' -eq $false) "settings=$($s.result.text -replace '\s+', ' ')"
    } -KeepData }

    # ---- G11: pictures --------------------------------------------------------------------------------------------------------------------
    foreach ($v in @(@("full", $Exes.full, $dFull, "tpl-full"), @("rf", $Exes.rf, $dRf, "tpl-rf"))) {
        $vt = $v[0]; $appExe = $v[1]; $title = $v[2]; $stem = $v[3]
        Section "G11 $vt" { Invoke-Run $appExe "G11-$vt" {
            param($p, $log)
            $h = Test-Start "G11 $vt" $p $log $title
            $made = @()
            foreach ($mode in "dark", "light") {
                [void](Send-Control $p "theme builtin:$stem-$mode")
                Start-Sleep -Milliseconds 500
                # Home, each Settings pane (the toolbar's picker names the pane), the editor page
                [void](Send-Control $p "page home")
                Start-Sleep -Milliseconds 800
                $made += (Save-Shot $p "template-$vt-$mode-home.png")
                [void](Send-Control $p "page settings")
                foreach ($pane in "general", "appearance", "about") {
                    [void](Send-Control $p "pane $pane")
                    Start-Sleep -Milliseconds 800
                    $made += (Save-Shot $p "template-$vt-$mode-settings-$pane.png")
                }
                # the licences Sheet over the About pane, then closed again
                [void](Send-Control $p "notices open")
                Start-Sleep -Milliseconds 900
                $made += (Save-Shot $p "template-$vt-$mode-licenses-sheet.png")
                [void](Send-Control $p "notices close")
                Start-Sleep -Milliseconds 400
                [void](Send-Control $p "page themes")
                Start-Sleep -Milliseconds 800
                $made += (Save-Shot $p "template-$vt-$mode-themes.png")
                # a window under 760 px: the docked sidebar hides and the toolbar's toggle opens it as an overlay
                [void](Send-Control $p "page home")
                [void](Send-Control $p "size 700 640")
                Start-Sleep -Milliseconds 900
                $made += (Save-Shot $p "template-$vt-$mode-home-narrow.png")
                # the window's minimum width (560 px): the Appearance pane stacks the Theme Files row
                [void](Send-Control $p "page settings")
                [void](Send-Control $p "pane appearance")
                [void](Send-Control $p "size 560 640")
                Start-Sleep -Milliseconds 900
                $made += (Save-Shot $p "template-$vt-$mode-settings-appearance-narrow.png")
                [void](Send-Control $p "size 960 640")
                Start-Sleep -Milliseconds 400
            }
            $files = @($made | Where-Object { $_ } | ForEach-Object { Get-Item $_ })
            $stale = @($files | Where-Object { $_.Length -lt 10KB })
            Check "G11 $vt pictures: 16 of them (Home, 3 Settings panes, the licences Sheet, the editor, Home narrow, Appearance at 560 px; both themes), each above 10 KB" ($files.Count -eq 16 -and $stale.Count -eq 0) (($files | ForEach-Object { "$($_.Name) $([math]::Round($_.Length / 1KB)) KB" }) -join ", ")
        } }
    }

    # ---- G12: the minimal variant ----------------------------------------------------------------------------------------------------------
    Section "G12" { Invoke-Run $Exes.minimal "G12" {
        param($p, $log)
        $h = Test-Start "G12" $p $log $dMin
        $r = Send-Control $p "ping"
        Check "G12 ping: no tray in this build" ($r.ok -and $r.result.tray -eq $false) ""
        # no autostart and no tray: no General pane, Settings opens on Appearance and a request for General is refused
        $r = Send-Control $p "pane general"
        $ping = Send-Control $p "ping"
        Check "G12 no General pane in this build: the pane is Appearance, 'pane general' is refused" ($r -and -not $r.ok -and $ping.result.pane -eq "appearance") "error=$($r.error) pane=$($ping.result.pane)"
        Test-ThemeSwitch "G12" $p $log $h "builtin:tpl-minimal-dark"
        [void](Send-Control $p "close")
        $exited = $p.WaitForExit(3000)
        Check "G12 close ends the process (no tray: the loop ends with the window)" ($exited -and $p.ExitCode -eq 0) "exited=$exited code=$(if ($exited) { $p.ExitCode })"
    } }

    # ---- G13: the release test-control build of full (and the startup times) ------------------------------------------------------------------
    $startups = @()
    Section "G13" { Invoke-Run $Exes.release "G13" {
        param($p, $log)
        $h = Test-Start "G13" $p $log $dFull
        $script:Startups += $script:LastStartupMs
        $r = Send-Control $p "ping"
        Check "G13 ping works in the release build" ($r.ok -and $r.result.quiet -eq $true) ""
        Test-ThemeSwitch "G13" $p $log $h "builtin:tpl-full-dark"
        $r = Send-Control $p "quit"
        $exited = $p.WaitForExit(4000)
        Check "G13 quit ends the process with code 0" ($exited -and $p.ExitCode -eq 0) "exited=$exited code=$(if ($exited) { $p.ExitCode })"
    } }
    foreach ($i in 1..2) {
        Section "G13 startup $i" { Invoke-Run $Exes.release "G13-startup$i" {
            param($p, $log)
            $shown = Wait-Log $log { $_.ev -eq "quiet-shown" } 15000
            if ($shown) { $script:Startups += ($shown.t - $script:T0) }
        } }
    }
    Note ("startup of the release exe, process start to quiet-shown: " + ($script:Startups -join ", ") + " ms")

    # ---- G15: cleanup ---------------------------------------------------------------------------------------------------------------------------
    Reset-AppData
    if (Test-Path $ThemesDir) { Remove-Item $ThemesDir -Recurse -Force -ErrorAction SilentlyContinue }
    $leftData = Test-Path (Join-Path $env:APPDATA $AppId)
    $leftRun = Get-RegValue $RunKey $AppId; $leftAppr = Get-RegValue $ApprKey $AppId
    $leftProc = @(Get-Process -Name "tpl-full", "tpl-minimal", "tpl-rf" -ErrorAction SilentlyContinue | Where-Object { $script:AppPids -contains $_.Id })
    Check "G15 cleanup: %APPDATA%\$AppId removed, no Run or StartupApproved value, no process left" (-not $leftData -and $null -eq $leftRun -and $null -eq $leftAppr -and $leftProc.Count -eq 0) "appdata=$leftData run=$leftRun approved=$($null -ne $leftAppr) processes=$($leftProc.Count)"
}
$script:Startups = @()

# ======================================================================================================================
# Main
# ======================================================================================================================

$script:WatcherBad = $false
$mode = if ($Gui) { "GUI part (G1-G17)" } else { "static part (S1-S15)" }
"check-template: $mode, kit $Root"
try {
    if ($Gui) { Section "gui" { Test-Gui } } else { Section "static" { Test-Static } }
} finally {
    $after = Get-KitState
    # S14: the proof leaves the kit as it found it (the samples, the bin folder and the pictures are git-ignored)
    $same = ($after.Status -eq $KitBefore.Status -and $after.Templates -eq $KitBefore.Templates -and $after.Lock -eq $KitBefore.Lock)
    Check "S14 the kit is untouched: the template files, git status of them and Cargo.lock are as they were at the start" $same $(if (-not $same) { "templates changed: $($after.Templates -ne $KitBefore.Templates); lock changed: $($after.Lock -ne $KitBefore.Lock); git status:`n$($after.Status)" } else { "" })
}
if (-not $Gui) {
    "---- timings ----"
    $Timings.GetEnumerator() | ForEach-Object { "  {0,-52} {1}" -f $_.Key, $_.Value }
    "---- release exe sizes ----"
    $Sizes.GetEnumerator() | ForEach-Object { "  {0,-24} {1,12:N0} bytes  {2,7:N2} MiB" -f $_.Key, $_.Value, ($_.Value / 1MB) }
    [pscustomobject]@{ timings = $Timings; sizes = $Sizes } | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $Check "result.json")
}
"$($script:Fail) check(s) failed"
if ($script:WatcherBad) { exit 2 }
if ($script:Fail -gt 0) { exit 1 }
exit 0
