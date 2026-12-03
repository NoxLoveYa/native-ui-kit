# Shared helpers of the manual-check scripts of nuk-shell (see docs/design/phase-2-skeleton-notes.md).
#
# FOCUS-TAKING. These scripts drive the example window with REAL input: they call SetForegroundWindow and
# SetCursorPos, send mouse and key events, and read the screen. They steal the focus from whatever the owner is doing
# (a fullscreen game included), so each of them refuses to run unless it is started with -AllowFocus, and only when
# nobody is using the machine. For checks that never take the focus use gallery\scripts (quiet mode, no input).
#
# Build the example first:  cargo build -p nuk-shell --example chrome --all-features
# Run (nobody at the keyboard):
#   powershell -NoProfile -ExecutionPolicy Bypass -File crates\nuk-shell\scripts\<script>.ps1 -AllowFocus
# Screenshots go to docs/design/phase-2-shots. Win32 helpers: tools\win (W.Read.cs + W.Input.cs, shared with the gallery).
#
# Every script declares `[switch]$AllowFocus` in its param block, and dot-sources this file, which checks it.
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = (Resolve-Path (Join-Path $Here "..\..\..")).Path
. (Join-Path $Root "tools\win\common.ps1")
Assert-AllowFocus $AllowFocus $(if ($MyInvocation.PSCommandPath) { Split-Path -Leaf $MyInvocation.PSCommandPath } else { "this script" })
$Scratch = Join-Path $env:TEMP "nuk-shell-checks"      # state files, logs
New-Item -ItemType Directory -Force $Scratch | Out-Null
Import-WinTools -WithInput
$Exe = Join-Path $Root "target\debug\examples\chrome.exe"
$Shots = Join-Path $Root "docs\design\phase-2-shots"
New-Item -ItemType Directory -Force $Shots | Out-Null

# Starts the example WITHOUT a console window (a console window would cover the window under test), optionally
# capturing stderr (read it with $p.StandardError.ReadToEnd() after the process ended).
function Start-Example([string[]]$ArgList, [hashtable]$Env = @{}, [string]$ErrFile = "") {
    $psi = New-HiddenProcessInfo $Exe $ArgList $Env
    $psi.RedirectStandardError = [bool]$ErrFile
    return [System.Diagnostics.Process]::Start($psi)
}

# the example window of a process (title "nuk-shell chrome example")
function Find-Window($proc, [int]$timeoutMs = 8000, [bool]$visible = $true) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
        foreach ($h in [W]::Windows([uint32]$proc.Id, $visible)) {
            if ([W]::Title($h) -like "nuk-shell chrome example*") { return $h }
        }
        Start-Sleep -Milliseconds 20
    }
    return [IntPtr]::Zero
}

function Stop-Example($proc) {
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
}

function Read-State($path) {
    if (-not (Test-Path $path)) { return @{} }
    $h = @{}
    try { (Get-Content $path -Raw).Trim() -split ' ' | ForEach-Object { $kv = $_ -split '='; if ($kv.Count -eq 2) { $h[$kv[0]] = $kv[1] } } } catch {}
    return $h
}
