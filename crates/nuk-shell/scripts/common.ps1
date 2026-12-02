# Shared helpers of the manual-check scripts of nuk-shell (see docs/design/phase-2-skeleton-notes.md).
# Build the example first:  cargo build -p nuk-shell --example chrome --all-features
# The scripts drive the example window with real input (they move the mouse and press keys), keep it on top
# without taking focus, and write screenshots to docs/design/phase-2-shots. Run them with
#   powershell -NoProfile -ExecutionPolicy Bypass -File crates\nuk-shell\scripts\<script>.ps1
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = (Resolve-Path (Join-Path $Here "..\..\..")).Path
$Scratch = Join-Path $env:TEMP "nuk-shell-checks"      # state files, logs
New-Item -ItemType Directory -Force $Scratch | Out-Null
Add-Type -ReferencedAssemblies System.Drawing -Path (Join-Path $Here "W.cs")
[W]::Init()
$Exe = Join-Path $Root "target\debug\examples\chrome.exe"
$Shots = Join-Path $Root "docs\design\phase-2-shots"
New-Item -ItemType Directory -Force $Shots | Out-Null

# Starts the example WITHOUT a console window (a console window would cover the window under test), optionally
# capturing stderr (read it with $p.StandardError.ReadToEnd() after the process ended).
function Start-Example([string[]]$ArgList, [hashtable]$Env = @{}, [string]$ErrFile = "") {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardError = [bool]$ErrFile
    $psi.Arguments = ($ArgList | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join ' '
    foreach ($k in $Env.Keys) { $psi.EnvironmentVariables[$k] = [string]$Env[$k] }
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
