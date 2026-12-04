# run-watched.ps1: run one gallery check script with the focus watcher (fg-watch.ps1) active.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-themes.ps1
#
# -Script is a file name in this folder, or a full path.
#
# One run at a time. The watcher starts first (hidden, no window), the check runs, then the watcher is stopped through
# its stop file and its summary is printed. Exit code: 0 = no foreground or cursor-clip change and no failed check;
# 2 = the watcher saw a change (stop all GUI runs and report: read the `quiet-shown` line of the gallery log);
# 1 = the check itself threw; otherwise the larger of the FAIL lines the script printed and the number of its closing
# "N check(s) failed" line, so a script that prints FAIL lines never exits 0 (a count of 1 or 2 looks like the codes above:
# the run-watched line "run-watched: N failed check(s)" says which it is).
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

# Several devs may run checks at once: take a lock (a named mutex in the `Local\` namespace: per logon session, not machine-wide)
# so only one gallery GUI run happens at a time in this session, then
# build the test-control gallery in the normal `target` (the same world as `cargo kit-gui`) and run a COPY of the exe
# (target\gui-test\nuk-gallery.exe), so a parallel `cargo build --workspace` cannot overwrite it mid-run.
$gui = New-Object System.Threading.Mutex($false, "Local\nuk-gallery-gui-run")
"run-watched: waiting for the GUI-run lock..."
try { [void]$gui.WaitOne() } catch [System.Threading.AbandonedMutexException] { }
$Root = Split-Path -Parent (Split-Path -Parent $Here)
. (Join-Path $Here "build-test-gallery.ps1")
try { $env:NUK_GALLERY_EXE = Build-TestGallery $Root }
catch { $gui.ReleaseMutex(); throw "run-watched: $_" }

$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = (Get-Process -Id $PID).Path
$psi.Arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $Here 'fg-watch.ps1')`" -OutFile `"$csv`" -StopFile `"$stop`""
$psi.UseShellExecute = $false
$psi.CreateNoWindow = $true
$psi.RedirectStandardOutput = $true
$watcher = [System.Diagnostics.Process]::Start($psi)
Start-Sleep -Milliseconds 1500    # a few rows before the gallery starts

$code = 0
# The script's own output is kept (and still shown, in order) so its FAIL lines can be counted: a script that prints FAIL lines
# but does not throw (check-themes.ps1) must not exit 0.
$lines = [System.Collections.Generic.List[string]]::new()
try {
    & $(if ([IO.Path]::IsPathRooted($Script)) { $Script } else { Join-Path $Here $Script }) *>&1 | ForEach-Object { $s = "$_"; $lines.Add($s); $s }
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
# The larger of the FAIL lines the script printed and the number of its closing "N check(s) failed" line (a check may fail
# without a line of its own; check-phase4.ps1's Run-Script does the same).
$failed = @($lines | Where-Object { $_ -match "^FAIL " }).Count
$closing = @($lines | Where-Object { $_ -match "^\d+ check\(s\) failed" }) | Select-Object -Last 1
if ($closing -match "^(\d+) check\(s\) failed") { $failed = [math]::Max($failed, [int]$Matches[1]) }
if ($failed -gt 0) {
    "run-watched: $failed failed check(s) in $Script"
    $code = [math]::Max($code, $failed)
}
exit $code
