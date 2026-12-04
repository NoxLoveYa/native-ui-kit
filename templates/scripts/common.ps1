# Shared helpers of check-template.ps1 (docs/design/phase-5-app-template.md, section 9), modelled on
# gallery/scripts/common.ps1. Dot-source it.
#
# THE GUI PART NEVER TAKES THE FOCUS, AND NEVER USES UI AUTOMATION. A generated app is started with
# `--quiet --control stdin --log <file>` (a `test-control` build): its windows are created inactive, get
# WS_EX_NOACTIVATE and sit on the second monitor, one command per line goes to its stdin, and the JSON result line of
# each command is read from the log file. Pictures are taken by the app itself (PrintWindow of its own window, never the
# screen). Reads of window properties go through tools\win\W.Read.cs (reads only); W.Input.cs is never loaded. The scripts
# never call SetForegroundWindow, BringWindowToTop, AttachThreadInput, SwitchToThisWindow, SendInput, keybd_event,
# mouse_event or SetFocus, never move the cursor, and never open a file dialog, a tray menu or the snap flyout.
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = (Resolve-Path (Join-Path $Here "..\..")).Path
. (Join-Path $Root "tools\win\common.ps1")
Import-WinTools          # reads only
$Check = Join-Path $Root "target\template-check"
$CheckTarget = Join-Path $Check "target"                  # the shared CARGO_TARGET_DIR of every sample
$Shots = Join-Path $Root "docs\design\phase-hig-shots"    # git-ignored (they show the owner's desktop backdrop); every picture is named template-*
$Scratch = Join-Path $env:TEMP "nuk-template-checks"
$script:Cn = 0           # commands sent so far (the app numbers them the same way)
$script:ALog = $null     # the --log file of the running app
$script:AppPids = @()    # every app process this run started

# ---- logging of the proof ------------------------------------------------------------------------------------------

$script:Fail = 0
function Check([string]$id, [bool]$ok, [string]$detail = "") {
    if ($ok) { Write-Host "PASS $id  $detail" } else { $script:Fail++; Write-Host "FAIL $id  $detail" }
}
function Note([string]$text) { Write-Host "  $text" }

# ---- reading the registry (the autostart check only reads, plus the cleanup of what the run created) ----------------

function Get-RegValue([string]$key, [string]$name) {
    try { return (Get-ItemProperty -Path $key -Name $name -ErrorAction Stop).$name } catch { return $null }
}

# ---- the app under test --------------------------------------------------------------------------------------------

# Starts a generated app without a console window, quiet, with the control channel on stdin. $ExtraArgs come before the
# flags the proof always adds. Returns the process; its --log file is $Log. The proof's own app id keeps it away from an
# instance the owner may have open (and from the real autostart value).
function Start-App([string]$Exe, [string]$Log, [string]$AppId, [string]$ThemesDir, [string[]]$ExtraArgs = @(), [int]$ReadyMs = 20000) {
    # The literal --quiet is what the channel requires; NUK_QUIET alone would not start it.
    $argList = @("--quiet", "--control", "stdin", "--log", $Log, "--app-id", $AppId, "--themes-dir", $ThemesDir) + $ExtraArgs
    $psi = New-HiddenProcessInfo $Exe $argList @{ NUK_QUIET = "1" }
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    Remove-Item $Log -ErrorAction SilentlyContinue
    $script:Cn = 0
    $script:ALog = $Log
    $script:T0 = Now-Ms
    $p = [System.Diagnostics.Process]::Start($psi)
    $script:AppPids += $p.Id                       # the watcher check asks whether any of these was ever the foreground
    $p.BeginOutputReadLine()                       # drop stdout: never let the pipe fill
    $script:StdErr = $p.StandardError.ReadToEndAsync()
    # An app built without `--features test-control` ignores the channel; stop here, not after every command timed out.
    $ready = Wait-Log $Log { $_.ev -eq "control-ready" -or $_.ev -eq "control-refused" } $ReadyMs
    if (-not $ready -or $ready.ev -eq "control-refused") {
        Stop-App $p
        throw "the app has no stdin control channel (build it with --features test-control): $Exe"
    }
    return $p
}

# The JSON lines of a log file.
function Read-Log([string]$path = $script:ALog) {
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

# One command: write the line to the app's stdin, return its result line from the log (ev "control": n, ok, result or
# error), or $null on a timeout. ASCII only (stdin is read as UTF-8; the paths of the checks are ASCII).
function Send-Control($proc, [string]$line, [int]$timeoutMs = 8000) {
    $script:Cn++
    $n = $script:Cn
    $proc.StandardInput.WriteLine($line)
    $proc.StandardInput.Flush()
    $hit = Wait-Log $script:ALog { $_.ev -eq "control" -and $_.n -eq $n } $timeoutMs
    if (-not $hit) { Write-Host "  (no answer to command $n '$line' within $timeoutMs ms)" }
    return $hit
}

# The main window's handle from the `quiet-shown` line (IntPtr), or Zero.
function Wait-MainWindow([int]$timeoutMs = 10000) {
    $shown = Wait-Log $script:ALog { $_.ev -eq "quiet-shown" } $timeoutMs
    if ($shown -and $shown.hwnd) { return [IntPtr][int64]$shown.hwnd }
    return [IntPtr]::Zero
}

# Ends the run: `quit` over the channel; only an app that did not end in 4 s is killed (our own process only).
function Stop-App($proc) {
    if (-not $proc) { return }
    if (-not $proc.HasExited) {
        try { $proc.StandardInput.WriteLine("quit"); $proc.StandardInput.Flush() } catch {}
        if (-not $proc.WaitForExit(4000)) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue; Write-Host "  (the app did not end on `quit`; killed)" }
    }
    if ($script:StdErr -and $script:StdErr.Wait(1000) -and $script:StdErr.Result.Trim()) {
        # A debug build logs its JSON lines to stderr too; show only what is not one of them.
        $other = @($script:StdErr.Result -split "`r?`n" | Where-Object { $_.Trim() -and $_ -notmatch '^\{"' })
        if ($other.Count) { Write-Host ("  stderr of the app:`n    " + ($other -join "`n    ")) }
    }
}

# A picture of the app window: the app writes it itself. Returns the path, or $null.
function Save-Shot($proc, [string]$name) {
    $path = Join-Path $Shots $name
    $r = Send-Control $proc "shot $path"
    if (-not $r -or -not $r.ok) { Write-Host "  shot failed: $($r.error)"; return $null }
    return $path
}

# Pixel colour of the picture the app reads from itself, within a tolerance of 4 per channel.
function Near($px, [int]$r, [int]$g, [int]$b) { [math]::Abs($px.r - $r) -le 4 -and [math]::Abs($px.g - $g) -le 4 -and [math]::Abs($px.b - $b) -le 4 }

# ---- cargo ---------------------------------------------------------------------------------------------------------

# Runs a native command to its end with stdout and stderr in one log file. Returns the exit code. $Env: extra variables.
function Invoke-Native([string]$Exe, [string[]]$ArgList, [string]$Dir, [string]$LogPath, [hashtable]$Env = @{ }) {
    $psi = New-HiddenProcessInfo $Exe $ArgList $Env
    $psi.WorkingDirectory = $Dir
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $p = [System.Diagnostics.Process]::Start($psi)
    $out = $p.StandardOutput.ReadToEndAsync()
    $err = $p.StandardError.ReadToEndAsync()
    $p.WaitForExit()
    [System.IO.File]::WriteAllText($LogPath, $out.Result + $err.Result)
    return $p.ExitCode
}

# Runs cargo in a sample folder with the shared target dir and warnings denied (CARGO_BUILD_WARNINGS=deny: it does not change the compiler flags, so
# the dependencies compile once per profile). Returns the exit code; the output goes to the log file and is shown only
# on a failure.
function Invoke-Cargo([string]$Dir, [string[]]$CargoArgs, [string]$LogName) {
    $log = Join-Path $Scratch $LogName
    $code = Invoke-Native "cargo" $CargoArgs $Dir $log @{ CARGO_TARGET_DIR = $CheckTarget; CARGO_BUILD_WARNINGS = "deny" }
    if ($code -ne 0) {
        Write-Host "  cargo $($CargoArgs -join ' ') failed in $Dir (log: $log); the last lines:"
        Get-Content $log -Tail 30 | ForEach-Object { Write-Host "    $_" }
    }
    return $code
}

# The versions per package name of a Cargo.lock: name -> sorted unique versions.
function Read-LockVersions([string]$path) {
    $map = @{}
    $name = $null
    foreach ($line in Get-Content $path) {
        if ($line -match '^name = "(.+)"$') { $name = $Matches[1] }
        elseif ($name -and $line -match '^version = "(.+)"$') {
            if (-not $map.ContainsKey($name)) { $map[$name] = New-Object System.Collections.Generic.SortedSet[string] }
            [void]$map[$name].Add($Matches[1])
            $name = $null
        }
    }
    return $map
}
