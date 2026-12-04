# Shared helpers of the gallery checks (see docs/design/phase-2-skeleton-notes.md, "Gallery: quiet mode").
# Build first, WITH the test channel (it is a cargo feature, off in a normal build):
#   cargo kit-gui          (= cargo build --workspace --features nuk-gallery/test-control; docs/dev/build-and-check.md)
#
# THESE SCRIPTS NEVER TAKE THE FOCUS, AND NEVER USE UI AUTOMATION. They start the real gallery with
# `--quiet --control stdin --log <file>` (windows are created inactive, get WS_EX_NOACTIVATE, and sit on the second
# monitor), write one command per line to its stdin, and read the JSON result line of each command from the log file.
# The commands are listed in gallery/src/control.rs (page, theme, inspect, reload, list, diag, autostart, compare,
# pixel, shot, ping, quit). Pictures are taken by the gallery itself (PrintWindow of its own windows, never the screen).
# Reads of window properties go through tools\win\W.Read.cs (find, rect, style, DWM attribute, foreground: all reads);
# the focus-taking half, W.Input.cs, is never loaded here. The scripts never call SetForegroundWindow, BringWindowToTop,
# AttachThreadInput, SwitchToThisWindow, SendInput, keybd_event, mouse_event or SetFocus, never move the cursor, and
# never open a file dialog, a tray menu or the snap flyout. Run with
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script <script>.ps1
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = (Resolve-Path (Join-Path $Here "..\..")).Path
. (Join-Path $Root "tools\win\common.ps1")
. (Join-Path $Here "build-test-gallery.ps1")      # Build-TestGallery (the release gallery of the perf A/B)
Import-WinTools          # reads only
$Exe = if ($env:NUK_GALLERY_EXE) { $env:NUK_GALLERY_EXE } else { Join-Path $Root "target\debug\nuk-gallery.exe" }
$Shots = Join-Path $Root "docs\design\phase-2-shots"
$Shots3 = Join-Path $Root "docs\design\phase-3-shots"      # Phase 3 pictures (git-ignored, like phase-2-shots)
$ShotsHig = Join-Path $Root "docs\design\phase-hig-shots"    # HIG redesign pictures (git-ignored, like the earlier shot folders)
$Scratch = Join-Path $env:TEMP "nuk-gallery-checks"
New-Item -ItemType Directory -Force $Shots, $Shots3, $ShotsHig, $Scratch | Out-Null
$script:Cn = 0          # commands sent so far (the gallery numbers them the same way)
$script:GLog = $null    # the --log file of the running gallery

# Starts the gallery without a console window, quiet, with the control channel on stdin. Every run uses
# --app-id nuk-gallery-quiet-test (one run at a time), so it never meets (or forwards its arguments to) a gallery the
# owner may have open. $Log is the --log file (the results of the commands go there).
function Start-Gallery([string[]]$ArgList, [string]$Log, [hashtable]$Env = @{ }) {
    if ($ArgList -notcontains "--app-id") { $ArgList = @("--app-id", "nuk-gallery-quiet-test") + $ArgList }
    # The literal --quiet is what the channel requires; NUK_QUIET alone would not start it.
    $ArgList = $ArgList + @("--quiet", "--control", "stdin", "--log", $Log)
    $Env = $Env + @{ NUK_QUIET = "1" }
    $psi = New-HiddenProcessInfo $Exe $ArgList $Env
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    Remove-Item $Log -ErrorAction SilentlyContinue
    $script:Cn = 0
    $script:GLog = $Log
    $p = [System.Diagnostics.Process]::Start($psi)
    $p.BeginOutputReadLine()                              # the same lines go to --log: drop them, never let the pipe fill
    $script:StdErr = $p.StandardError.ReadToEndAsync()
    # A gallery built without `--features test-control` ignores the channel and says so in the log. Stop here, not
    # after every command has timed out.
    $ready = Wait-Log $Log { $_.ev -eq "control-ready" -or $_.ev -eq "control-refused" } 15000
    if (-not $ready -or $ready.ev -eq "control-refused") {
        Stop-Gallery $p
        throw "the gallery has no stdin control channel. Build it with:  cargo kit-gui"
    }
    return $p
}

# The JSON lines of the --log file.
function Read-Log([string]$path = $script:GLog) {
    if (-not (Test-Path $path)) { return @() }
    $lines = $null
    for ($i = 0; $i -lt 10 -and -not $lines; $i++) { try { $lines = Get-Content $path -ErrorAction Stop } catch { Start-Sleep -Milliseconds 30 } }
    return @($lines | Where-Object { $_ } | ForEach-Object { $_ | ConvertFrom-Json })
}

function Wait-Log([string]$path, [scriptblock]$pred, [int]$timeoutMs = 5000) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
        $hit = Read-Log $path | Where-Object $pred | Select-Object -First 1
        if ($hit) { return $hit }
        Start-Sleep -Milliseconds 10
    }
    return $null
}

# Unix time in ms (the clock of the log lines).
function Now-Ms { return [int64]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()) }

# One command: write the line to the gallery's stdin, return its result line from the log (ev "control": n, ok,
# result or error), or $null on a timeout. ASCII only (stdin is read as UTF-8; paths of the checks are ASCII).
function Send-Control($proc, [string]$line, [int]$timeoutMs = 8000) {
    $script:Cn++
    $n = $script:Cn
    $proc.StandardInput.WriteLine($line)
    $proc.StandardInput.Flush()
    $hit = Wait-Log $script:GLog { $_.ev -eq "control" -and $_.n -eq $n } $timeoutMs
    if (-not $hit) { Write-Host "  (no answer to command $n '$line' within $timeoutMs ms)" }
    return $hit
}

# Wait until the main window exists natively; returns its handle (IntPtr), or Zero.
function Wait-MainWindow($proc, [int]$timeoutMs = 10000) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
        $r = Send-Control $proc "ping" 3000
        $main = $r.result.windows | Where-Object { -not $_.compare } | Select-Object -First 1
        if ($main) { return [IntPtr][int64]$main.hwnd }
        Start-Sleep -Milliseconds 100
    }
    return [IntPtr]::Zero
}

# Ends the run: `quit` over the channel; only a gallery that did not end in 4 s is killed (our own process only).
function Stop-Gallery($proc) {
    if (-not $proc -or $proc.HasExited) { return }
    try { $proc.StandardInput.WriteLine("quit"); $proc.StandardInput.Flush() } catch {}
    if (-not $proc.WaitForExit(4000)) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    if ($script:StdErr -and $script:StdErr.Wait(1000) -and $script:StdErr.Result.Trim()) { Write-Host ("stderr of the gallery:`n" + $script:StdErr.Result) }
}

# A picture of the gallery window(s): the gallery writes it itself. Returns the path of the main window's file.
function Save-Shot($proc, [string]$name) {
    $path = Join-Path $Shots $name
    $r = Send-Control $proc "shot $path"
    if (-not $r -or -not $r.ok) { Write-Host "  shot failed: $($r.error)"; return $null }
    return $path
}
