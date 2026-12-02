# Shared helpers of the gallery checks (see docs/design/phase-2-skeleton-notes.md, "Gallery: owner checks").
# Build first:  cargo build -p nuk-gallery
#
# THESE SCRIPTS NEVER TAKE THE FOCUS. They start the real gallery with --no-activate (windows are created inactive and
# get WS_EX_NOACTIVATE), read its --log file, read window properties, and press buttons only through UI Automation
# patterns (Invoke / Toggle), which do not focus. They never call SetForegroundWindow, BringWindowToTop,
# AttachThreadInput, SwitchToThisWindow, SendInput, keybd_event, mouse_event or SetFocus, never move the cursor, and
# never open a file dialog, a tray menu or the snap flyout. Pictures are of the gallery window ONLY (PrintWindow into
# a bitmap), never of the screen. Windows are placed far off the right edge of the desktop, so they cannot cover
# anything the owner is using. Run with
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\<script>.ps1
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = (Resolve-Path (Join-Path $Here "..\..")).Path
Add-Type -ReferencedAssemblies System.Drawing -Path (Join-Path $Here "G.cs")
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
[G]::Init()
$Exe = Join-Path $Root "target\debug\nuk-gallery.exe"
$Shots = Join-Path $Root "docs\design\phase-2-shots"
$Scratch = Join-Path $env:TEMP "nuk-gallery-checks"
New-Item -ItemType Directory -Force $Shots, $Scratch | Out-Null
$UIA = [System.Windows.Automation.AutomationElement]
# Logical x of windows: past the right edge of any desktop this machine has (2560 px wide), so they are not seen.
$OffX = 6000

# Starts the gallery without a console window and without activation. Every run uses --app-id nuk-gallery-quiet-test
# (one run at a time), so it never meets (or forwards its arguments to) a gallery the owner may have open.
function Start-Gallery([string[]]$ArgList, [hashtable]$Env = @{ }) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    if ($ArgList -notcontains "--app-id") { $ArgList = @("--app-id", "nuk-gallery-quiet-test") + $ArgList }
    # --quiet places the windows itself (first non-primary monitor); --pos is ignored in that mode.
    if ($ArgList -notcontains "--quiet") { $ArgList = $ArgList + @("--quiet") }
    $psi.EnvironmentVariables["NUK_QUIET"] = "1"
    foreach ($k in $Env.Keys) { $psi.EnvironmentVariables[$k] = [string]$Env[$k] }
    $psi.Arguments = ($ArgList | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join ' '
    return [System.Diagnostics.Process]::Start($psi)
}

function Find-GalleryWindow($proc, [string]$title = "nuk gallery", [int]$timeoutMs = 10000) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
        foreach ($h in [G]::Windows([uint32]$proc.Id, $true)) { if ([G]::Title($h) -eq $title) { return $h } }
        Start-Sleep -Milliseconds 20
    }
    return [IntPtr]::Zero
}

# The JSON lines of the --log file.
function Read-Log([string]$path) {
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

# Only processes this script started. The window is asked to close (WM_CLOSE, like the close button): the gallery
# quits itself, so its tray icon goes away with it.
function Stop-Gallery($proc) {
    if (-not $proc -or $proc.HasExited) { return }
    foreach ($h in [G]::Windows([uint32]$proc.Id, $true)) {
        if ([G]::Title($h) -like "nuk gallery*") { [G]::Close($h) }
    }
    if (-not $proc.WaitForExit(4000)) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
}

function Save-Shot($h, [string]$name) {
    $path = Join-Path $Shots $name
    [G]::Save($h, $path)
    return $path
}

# --- UI Automation (reads and Invoke/Toggle only) --------------------------------------------------------------------

function Find-Element($h, [string]$name, [int]$timeoutMs = 4000) {
    $root = $UIA::FromHandle($h)
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
        # $name is a -like pattern ("Reload", "Warnings Sample, 3 warnings*").
        $all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $all) { if ($e.Current.Name -like $name) { return $e } }
        Start-Sleep -Milliseconds 50
    }
    return $null
}

# Invoke the default action of an element (a button's click, a switch's toggle). Neither pattern focuses.
function Invoke-Element($e) {
    try { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); return $true } catch {}
    try { $e.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle(); return $true } catch {}
    return $false
}

function Dump-Names($h) {
    $root = $UIA::FromHandle($h)
    $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object {
        "{0,-22} {1}" -f $_.Current.ControlType.ProgrammaticName, $_.Current.Name
    }
}
