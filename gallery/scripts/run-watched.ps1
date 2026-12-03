# run-watched.ps1: run one gallery check script with the focus watcher (fg-watch.ps1) active.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-themes.ps1
#
# -Script is a file name in this folder, or a full path.
#
# One run at a time. The watcher starts first (hidden, no window), the check runs, then the watcher is stopped through
# its stop file and its summary is printed. Exit code: 0 = no foreground or cursor-clip change, 2 = a change (stop all
# GUI runs and report), 1 = the check itself threw.
param(
    [Parameter(Mandatory)] [string]$Script,
    [string]$Tag = ""
)
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$name = if ($Tag) { $Tag } else { [IO.Path]::GetFileNameWithoutExtension($Script) }
$scratch = Join-Path $env:TEMP "nuk-gallery-checks"
New-Item -ItemType Directory -Force $scratch | Out-Null
$csv = Join-Path $scratch "fg-$name.csv"
$stop = Join-Path $scratch "fg-$name.stop"
$summary = Join-Path $scratch "fg-$name.summary.txt"
Remove-Item $stop, $summary -ErrorAction SilentlyContinue

# Several devs may run checks at once: take a machine-wide lock so only one gallery GUI run happens at a time, then
# build the test-control gallery into its own target dir so a parallel `cargo build --workspace` cannot overwrite it.
$gui = New-Object System.Threading.Mutex($false, "Local\nuk-gallery-gui-run")
"run-watched: waiting for the GUI-run lock..."
try { [void]$gui.WaitOne() } catch [System.Threading.AbandonedMutexException] { }
$Root = Split-Path -Parent (Split-Path -Parent $Here)
$guiTarget = Join-Path $Root "target\gui-test"
Push-Location $Root
try {
    & cargo build -q -p nuk-gallery --features test-control --target-dir $guiTarget
    if ($LASTEXITCODE -ne 0) { $gui.ReleaseMutex(); throw "run-watched: building the test-control gallery failed" }
} finally { Pop-Location }
$env:NUK_GALLERY_EXE = Join-Path $guiTarget "debug\nuk-gallery.exe"

$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = (Get-Process -Id $PID).Path
$psi.Arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $Here 'fg-watch.ps1')`" -OutFile `"$csv`" -StopFile `"$stop`""
$psi.UseShellExecute = $false
$psi.CreateNoWindow = $true
$psi.RedirectStandardOutput = $true
$watcher = [System.Diagnostics.Process]::Start($psi)
Start-Sleep -Milliseconds 1500    # a few rows before the gallery starts

$code = 0
try {
    & $(if ([IO.Path]::IsPathRooted($Script)) { $Script } else { Join-Path $Here $Script })
} catch {
    "run-watched: the check threw: $_"
    $code = 1
} finally {
    Start-Sleep -Milliseconds 500
    New-Item -ItemType File -Force $stop | Out-Null
    if (-not $watcher.WaitForExit(8000)) { Stop-Process -Id $watcher.Id -Force -ErrorAction SilentlyContinue }
    "---- fg-watch ($name) ----"
    $watcher.StandardOutput.ReadToEnd()
    "exit code of the watcher: $($watcher.ExitCode)   csv: $csv"
    if ($watcher.ExitCode -ne 0) { $code = 2 }
    $gui.ReleaseMutex()
}
exit $code
