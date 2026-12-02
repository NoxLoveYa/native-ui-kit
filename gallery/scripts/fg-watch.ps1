# fg-watch.ps1: a passive recorder of "did anything take the focus or the mouse?" for supervised test runs.
#
# Every -IntervalMs (default 50) it writes one CSV row with:
#   t_ms            Unix time in ms (same clock as the gallery's --log lines)
#   fg_hwnd         GetForegroundWindow()
#   fg_pid          process id of that window (0 = no foreground window)
#   fg_title        its title
#   clip_set        1 when the cursor is clipped to a rectangle smaller than the virtual screen (GetClipCursor)
#   clip_l/t/r/b    the clip rectangle
#   cursor_x/y      GetCursorPos (a read; this script never moves it)
# It only READS. It never calls SetForegroundWindow, SetFocus, SetCursorPos, ClipCursor, SendInput, mouse_event or
# keybd_event, and it opens no window. Start it BEFORE the test, stop it AFTER (Ctrl+C, -DurationSec, or create the
# -StopFile). On exit it prints a summary: how many times the foreground pid, the foreground window and the clip
# rectangle changed, and the list of changes. Exit code 0 = no change at all, 2 = something changed.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\fg-watch.ps1 -OutFile $env:TEMP\fg.csv -DurationSec 60
#   powershell ... -File gallery\scripts\fg-watch.ps1 -OutFile $env:TEMP\fg.csv -StopFile $env:TEMP\fg.stop
#
# -IgnorePid: pids whose foreground time is not a "change" worth failing for (e.g. the owner's terminal), the rows are
# still written. Default: none, every change counts.
param(
    [string]$OutFile = (Join-Path $env:TEMP "fg-watch.csv"),
    [int]$IntervalMs = 50,
    [int]$DurationSec = 0,          # 0 = until Ctrl+C or the stop file
    [string]$StopFile = "",
    [int[]]$IgnorePid = @()
)
$ErrorActionPreference = "Stop"

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class FgW
{
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder sb, int n);
    [DllImport("user32.dll")] static extern bool GetClipCursor(out RECT r);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr v);

    public static void Init() { SetProcessDpiAwarenessContext(new IntPtr(-4)); }   // physical coordinates, like the gallery's

    public static long Fg() { return GetForegroundWindow().ToInt64(); }
    public static uint Pid(long h) { uint p = 0; GetWindowThreadProcessId(new IntPtr(h), out p); return p; }
    public static string Title(long h)
    {
        var sb = new StringBuilder(256);
        GetWindowText(new IntPtr(h), sb, 256);
        return sb.ToString();
    }
    public static int[] Clip()
    {
        RECT r; GetClipCursor(out r);
        int vl = GetSystemMetrics(76), vt = GetSystemMetrics(77), vw = GetSystemMetrics(78), vh = GetSystemMetrics(79);   // SM_*VIRTUALSCREEN
        bool clipped = !(r.L <= vl && r.T <= vt && r.R >= vl + vw && r.B >= vt + vh);
        return new[] { clipped ? 1 : 0, r.L, r.T, r.R, r.B };
    }
    public static int[] Cursor() { POINT p; GetCursorPos(out p); return new[] { p.X, p.Y }; }
}
"@
[FgW]::Init()

$dir = Split-Path -Parent $OutFile
if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
$sw = New-Object System.IO.StreamWriter($OutFile, $false, [System.Text.UTF8Encoding]::new($false))
$sw.AutoFlush = $true     # the file is complete even if the watcher is killed
$sw.WriteLine("t_ms,fg_hwnd,fg_pid,fg_title,clip_set,clip_l,clip_t,clip_r,clip_b,cursor_x,cursor_y")

$changes = New-Object System.Collections.Generic.List[string]
$rows = 0; $pidChanges = 0; $hwndChanges = 0; $clipChanges = 0
$last = $null
$clock = [System.Diagnostics.Stopwatch]::StartNew()
$end = if ($DurationSec -gt 0) { $DurationSec * 1000 } else { [long]::MaxValue }
$tick = 0
"fg-watch: writing $OutFile every $IntervalMs ms. Stop with Ctrl+C" + $(if ($DurationSec) { ", or wait $DurationSec s" } else { "" }) + $(if ($StopFile) { ", or create $StopFile" } else { "" })

try {
    while ($clock.ElapsedMilliseconds -lt $end) {
        if ($StopFile -and (Test-Path $StopFile)) { break }
        $now = [int64]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
        $h = [FgW]::Fg()
        $fgPid = if ($h -ne 0) { [FgW]::Pid($h) } else { 0 }
        $title = if ($h -ne 0) { [FgW]::Title($h) } else { "" }
        $clip = [FgW]::Clip()
        $cur = [FgW]::Cursor()
        $csvTitle = '"' + $title.Replace('"', '""') + '"'
        $sw.WriteLine(("{0},{1},{2},{3},{4},{5},{6},{7},{8},{9},{10}" -f $now, $h, $fgPid, $csvTitle, $clip[0], $clip[1], $clip[2], $clip[3], $clip[4], $cur[0], $cur[1]))
        $rows++
        $state = [pscustomobject]@{ H = $h; P = $fgPid; T = $title; C = ($clip -join ",") }
        if ($last) {
            if ($state.P -ne $last.P -and ($IgnorePid -notcontains $state.P) -and ($IgnorePid -notcontains $last.P)) {
                $pidChanges++
                $changes.Add(("{0} foreground pid {1} -> {2} ('{3}' -> '{4}')" -f $now, $last.P, $state.P, $last.T, $state.T))
            } elseif ($state.H -ne $last.H -and $state.P -eq $last.P) {
                $hwndChanges++
                $changes.Add(("{0} foreground window of pid {1} changed ('{2}' -> '{3}')" -f $now, $state.P, $last.T, $state.T))
            }
            if ($state.C -ne $last.C) {
                $clipChanges++
                $changes.Add(("{0} cursor clip {1} -> {2}" -f $now, $last.C, $state.C))
            }
        }
        $last = $state
        # Fixed cadence: sleep until the next tick, never a negative time.
        $tick++
        $wait = ($tick * $IntervalMs) - $clock.ElapsedMilliseconds
        if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
    }
} finally {
    $sw.Dispose()
    "fg-watch: $rows rows in {0:N1} s -> $OutFile" -f ($clock.ElapsedMilliseconds / 1000.0)
    "  foreground pid changes:    $pidChanges"
    "  foreground window changes: $hwndChanges (same process)"
    "  cursor clip changes:       $clipChanges"
    foreach ($c in $changes) { "  $c" }
}
if ($pidChanges + $hwndChanges + $clipChanges -gt 0) { exit 2 }
exit 0
