<#
.SYNOPSIS
Installs, updates and removes a test app for real, with the window and without.

The windows open on a desktop of their own, never on yours, and get their keys as messages. Everything is in a new
folder in the temporary folder, but for what an installation writes: the uninstall entry, the Start menu and a desktop
shortcut, all under the name "NUK Setup Test". Libraries that are none lie beside the setup: Windows would refuse to
start a program that loads one of them.

.EXAMPLE
.\test.ps1 -Jobs 2 -Shots ..\target\setup-windows
#>
param(
    # Pictures of the real windows go there.
    [string]$Shots,
    [int]$Jobs
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Desk {
    delegate bool Each(IntPtr window, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Startup {
        public int cb; public string reserved, desktop, title; public int x, y, w, h, cx, cy, fill, flags;
        public short show, reserved2; public IntPtr p, i, o, e;
    }
    [StructLayout(LayoutKind.Sequential)] struct Info { public IntPtr process, thread; public int pid, tid; }
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr security);
    [DllImport("user32")] static extern bool CloseDesktop(IntPtr desk);
    [DllImport("user32")] static extern bool SetThreadDesktop(IntPtr desk);
    [DllImport("user32")] static extern bool SetProcessDPIAware();
    [DllImport("user32")] static extern bool EnumDesktopWindows(IntPtr desk, Each each, IntPtr data);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32")] static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32")] static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string app, StringBuilder line, IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string folder, ref Startup startup, out Info info);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32")] static extern uint WaitForSingleObject(IntPtr handle, uint ms);
    [DllImport("kernel32")] static extern bool GetExitCodeProcess(IntPtr handle, out int code);

    static readonly string Name = "nuk-setup-test-" + System.Diagnostics.Process.GetCurrentProcess().Id;
    static IntPtr desk;

    public static void Open() {
        SetProcessDPIAware();
        desk = CreateDesktopW(Name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
        if (desk == IntPtr.Zero) throw new Exception("no desktop");
    }
    public static void Close() { CloseDesktop(desk); }

    // The handle of the process: Ended needs it.
    public static IntPtr Start(string line) {
        var startup = new Startup { desktop = Name };
        startup.cb = Marshal.SizeOf(startup);
        Info info;
        if (!CreateProcessW(null, new StringBuilder(line), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref startup, out info))
            throw new Exception(line + " did not start: " + Marshal.GetLastWin32Error());
        CloseHandle(info.thread);
        return info.process;
    }
    // The exit code, or null while it runs.
    public static int? Ended(IntPtr process) {
        if (WaitForSingleObject(process, 0) != 0) return null;
        int code; GetExitCodeProcess(process, out code);
        return code;
    }

    // Windows are only reachable from a thread on their desktop.
    static T On<T>(Func<T> work) {
        T result = default(T); Exception failed = null;
        var thread = new Thread(() => {
            try { if (!SetThreadDesktop(desk)) throw new Exception("no access to the desktop"); result = work(); }
            catch (Exception e) { failed = e; }
        });
        thread.Start(); thread.Join();
        if (failed != null) throw failed;
        return result;
    }
    static IntPtr Window() {
        var found = IntPtr.Zero;
        EnumDesktopWindows(desk, (w, d) => {
            Rect r; GetWindowRect(w, out r);
            if (!IsWindowVisible(w) || r.R - r.L < 300) return true;
            found = w;
            return false;
        }, IntPtr.Zero);
        return found;
    }
    public static bool HasWindow() { return On(() => Window() != IntPtr.Zero); }
    public static void Press(int key, int scan) {
        On(() => {
            var w = Window();
            PostMessageW(w, 0x100, (IntPtr)key, (IntPtr)(1 | scan << 16));
            PostMessageW(w, 0x101, (IntPtr)key, (IntPtr)(1 | scan << 16 | 3 << 30));
            return 0;
        });
    }
    public static void Picture(string file) {
        On(() => {
            var w = Window(); Rect r;
            if (!GetWindowRect(w, out r)) return 0;
            using (var bitmap = new Bitmap(r.R - r.L, r.B - r.T))
            using (var g = Graphics.FromImage(bitmap)) {
                var dc = g.GetHdc();
                PrintWindow(w, dc, 2);
                g.ReleaseHdc(dc);
                bitmap.Save(file);
            }
            return 0;
        });
    }
}
'@

$id = 'nuk.setup.test'
$name = 'NUK Setup Test'
$root = Join-Path ([IO.Path]::GetTempPath()) "nuk-setup-test-$PID"
$app = "$root\app"
$data = "$root\data"
$temp = "$root\temp"
$entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\${id}_is1"
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) "$name.lnk"
if (Test-Path $entry) { throw "$name is installed already: remove it first." }
New-Item -ItemType Directory $root, $temp, "$root\stage", "$root\downloads" | Out-Null
if ($Shots) { New-Item -ItemType Directory -Force $Shots | Out-Null; $Shots = (Resolve-Path $Shots).Path }

function Assert([bool]$Ok, [string]$What) {
    if (-not $Ok) { throw "Not so: $What" }
    Write-Host "  ok  $What"
}
function Wait-For([string]$What, [scriptblock]$Until, [int]$Seconds = 60) {
    $end = [DateTime]::Now.AddSeconds($Seconds)
    while (-not (& $Until)) {
        if ([DateTime]::Now -gt $end) { throw "Waited $Seconds s: $What" }
        Start-Sleep -Milliseconds 50
    }
}
# Until it has its effect: a window that has just opened may not listen yet.
function Press([ValidateSet('Enter', 'Esc')][string]$Key, [string]$What, [scriptblock]$Effect) {
    $script:again = [DateTime]::MinValue
    Wait-For $What {
        if (& $Effect) { return $true }
        if ([DateTime]::Now -gt $script:again) {
            if ($Key -eq 'Enter') { [Desk]::Press(0x0D, 0x1C) } else { [Desk]::Press(0x1B, 0x01) }
            $script:again = [DateTime]::Now.AddSeconds(1)
        }
        $false
    }
}
function Picture([string]$Name) { if ($Shots) { [Desk]::Picture("$Shots\$Name.png") } }
function Open([string]$Line) {
    $process = [Desk]::Start($Line)
    Wait-For 'the window opens' { [Desk]::HasWindow() }
    $process
}
function Test-Working { [bool](Get-ChildItem $temp -Directory | Where-Object Name -match '^[0-9a-f]{32}$' | Where-Object { Test-Path "$($_.FullName)\said" }) }
function Wait-Work { Wait-For 'the work ends' { -not (Test-Working) } }
function Get-Running { Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith("$root\", 'OrdinalIgnoreCase') } }
function Invoke-Silent([string]$Line) {
    $process = [Desk]::Start($Line)
    Wait-For "$Line ends" { $null -ne [Desk]::Ended($process) }
    [Desk]::Ended($process)
}
function Assert-Gone([string]$How) {
    $rest = { Get-Running | ForEach-Object Path; Get-ChildItem $temp | ForEach-Object Name }
    try { Wait-For 'everything has ended' { -not (& $rest) } }
    catch { throw "$_, but there is still: $(& $rest)" }
    $left = @($app, $entry, $startMenu, $desktop | Where-Object { Test-Path $_ })
    Assert ($left.Count -eq 0) "$How, and folder, entry, shortcuts, processes and temporary files are gone $left"
}
function Get-Version { (Get-ItemProperty $entry).DisplayVersion }

$before = $env:TEMP, $env:TMP, $env:LUMEN_SAVES
$held = $null
try {
    # ---- Two versions of the test app ----
    @"
#define AppName "$name"
#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif
#ifndef AppIcon
  #define AppIcon "$PSScriptRoot\sample\lumen.ico"
#endif
#define AppPublisher "native-ui-kit"
#define AppId "$id"
#define AppExe "lumen.exe"
#define AppDir "$app"
#define DataDir "$data"
#define QuitArgument "--quit"
#define Switch1 "desktopicon | off | Desktop shortcut"
#define Switch2 ""
#define WaitText "It saves your scenes first. This can take up to 40 seconds."
#define DoneText "You'll find it in the Start menu."
#define KeepText "Your scenes stay, for when you install it again."
#define DeleteText "Your scenes are deleted. This can't be undone."
"@ | Set-Content "$root\app.iss" -Encoding UTF8
    $give = @{ App = "$root\app.iss"; Out = "$root\downloads"; Jobs = $Jobs }
    & "$PSScriptRoot\build.ps1" @give -Version 1.0.0
    $target = (cargo metadata --format-version 1 --no-deps --manifest-path "$PSScriptRoot\Cargo.toml" | ConvertFrom-Json).target_directory
    Copy-Item "$target\setup-work\sample\lumen.exe" "$root\stage"
    # Something to copy, that does not get smaller.
    $random = [Random]::new(1)
    $block = [byte[]]::new(12MB)
    foreach ($i in 1..6) { $random.NextBytes($block); [IO.File]::WriteAllBytes("$root\stage\scenes-$i.bin", $block) }
    & "$PSScriptRoot\build.ps1" @give -Version 1.1.0 -Stage "$root\stage"
    $old, $new = '1.0.0', '1.1.0' | ForEach-Object { "`"$root\downloads\NUK-Setup-Test-Setup-$_.exe`"" }
    foreach ($dll in 'dwmapi', 'version', 'uxtheme', 'dwrite', 'comctl32', 'bcrypt', 'bcryptprimitives', 'uiautomationcore', 'cryptbase', 'textshaping', 'profapi', 'wintypes', 'windows.storage', 'propsys') {
        Set-Content "$root\downloads\$dll.dll" 'not a library'
    }

    [Desk]::Open()
    $env:TEMP = $env:TMP = $temp

    Write-Host 'Install, with the window'
    $window = Open $old
    Picture 'install'
    $own = @(Get-Running | ForEach-Object { $_.Modules.FileName } | Where-Object { $_ -like "$root\*" })
    Assert ($own.Count -eq 1) "no library comes from the folder of the setup: $($own | Split-Path -Leaf)"
    Assert ((Invoke-Silent $old) -eq 0 -and $null -eq [Desk]::Ended($window)) 'a second start leaves it to the first'
    Assert ((Invoke-Silent "$old /SILENT") -eq 3) 'a silent one says that the window is open'
    Press Enter 'the installation begins' { Test-Working }
    Wait-Work
    Assert ((Get-Version) -eq '1.0.0' -and (Test-Path "$app\lumen.exe") -and (Test-Path $startMenu)) 'it is installed'
    Assert (-not (Test-Path $desktop)) 'without the desktop shortcut'
    $uninstall = (Get-ItemProperty $entry).UninstallString
    Assert ($uninstall -eq "`"$app\uninstall.exe`" /REMOVE") 'Windows removes it with the window'
    $env:LUMEN_SAVES = 3000
    Press Enter 'the app starts' { Get-Running | Where-Object Path -eq "$app\lumen.exe" }
    Wait-For 'the window closes' { $null -ne [Desk]::Ended($window) }
    Assert ([Desk]::Ended($window) -eq 0) 'Enter starts the app and closes the window'
    New-Item -ItemType Directory $data | Out-Null
    Set-Content "$data\scene.txt" 'mine'

    Write-Host 'Update while the app runs and another program holds a file'
    $held = [IO.File]::Open("$app\uninstall.exe", 'Open', 'Read', 'Read')
    $window = Open $new
    Picture 'update'
    Press Enter 'the update begins' { Test-Working }
    Start-Sleep -Milliseconds 1500 # For the picture: the app takes 3 seconds to end.
    Picture 'waiting'
    Wait-Work
    Assert ((Get-Version) -eq '1.0.0' -and -not (Test-Path "$app\scenes-1.bin")) 'nothing was changed'
    Assert (Test-Path "$temp\$id setup log.txt") 'the log is there'
    Start-Sleep -Milliseconds 700 # For the picture.
    Picture 'failed'
    $held.Close()
    Press Enter 'it tries again' { Test-Working }
    $script:seen = @()
    Wait-For 'the work ends' {
        # What window.iss writes for the window.
        $now = Get-Content "$temp\*\said" -ErrorAction SilentlyContinue | Select-String '^progress (\d+)' | Select-Object -Last 1
        if ($now -and $now.Matches[0].Groups[1].Value -notin $script:seen) {
            $script:seen += $now.Matches[0].Groups[1].Value
            Picture 'updating'
        }
        -not (Test-Working)
    }
    Assert (@($script:seen | Where-Object { [int]$_ -in 1..999 }).Count -ge 2) "the progress is real: $script:seen"
    Assert ((Get-Version) -eq '1.1.0' -and (Test-Path "$app\scenes-6.bin")) 'the second try updates it'
    Press Esc 'the window closes' { $null -ne [Desk]::Ended($window) }
    Remove-Item "$temp\$id setup log.txt"

    Write-Host 'Remove and keep the data, with the window'
    Assert ((Invoke-Silent $uninstall) -eq 0) 'the one in the folder of the app hands over to a copy'
    Wait-For 'the window opens' { [Desk]::HasWindow() }
    Start-Sleep -Milliseconds 700 # For the picture.
    Picture 'remove'
    Press Enter 'the removal begins' { (Test-Working) -or -not (Test-Path $entry) }
    Wait-Work
    Press Esc 'the window closes' { -not [Desk]::HasWindow() }
    Assert-Gone 'it is removed'
    Assert ((Get-Content "$data\scene.txt") -eq 'mine') 'the data is still there'

    Write-Host 'Without the window'
    Assert ((Invoke-Silent "$new /SILENT /TASKS=desktopicon /LOG=`"$root\my log.txt`"") -eq 0) 'installed'
    Assert ((Test-Path $desktop) -and (Test-Path "$root\my log.txt")) 'with the switch and the log it was asked for'
    Assert ((Invoke-Silent "$new /SILENT") -eq 0 -and (Test-Path $desktop)) 'installed again, the switch stays on'
    Assert ((Invoke-Silent "$new /SILENT /TASKS=") -eq 0 -and -not (Test-Path $desktop)) 'and off'
    $held = [IO.File]::Open("$app\scenes-1.bin", 'Open', 'Read', 'Read')
    Assert ((Invoke-Silent "$new /SILENT") -eq 1) 'a failure returns 1'
    Assert ((Invoke-Silent "$new /REMOVE /SILENT") -eq 1 -and (Test-Path "$app\lumen.exe")) 'also when it is removed, and the app stays'
    $held.Close()
    Remove-Item "$temp\$id setup log.txt"
    Assert ((Invoke-Silent "$new /SILLY") -eq 2) 'an unknown argument returns 2'
    Assert ((Invoke-Silent (Get-ItemProperty $entry).QuietUninstallString) -eq 0) 'removed as winget does it'
    # Without the window Inno Setup keeps its copy of the uninstaller there, and deletes it when it removes something again.
    Wait-For 'Inno Setup lets go of its copy' {
        Remove-Item "$temp\is-*-uninstall.tmp" -Recurse -ErrorAction SilentlyContinue
        -not (Test-Path "$temp\is-*-uninstall.tmp")
    }
    Assert-Gone 'it is removed'
    Assert (Test-Path "$data\scene.txt") 'the data is still there'

    Write-Host 'Remove and delete the data'
    Assert ((Invoke-Silent "$new /SILENT") -eq 0) 'installed'
    $null = Invoke-Silent "$uninstall /DELETEDATA"
    Wait-For 'the window opens' { [Desk]::HasWindow() }
    Press Enter 'the removal begins' { (Test-Working) -or -not (Test-Path $entry) }
    Wait-Work
    Press Esc 'the window closes' { -not [Desk]::HasWindow() }
    Assert-Gone 'it is removed'
    Assert (-not (Test-Path $data)) 'the data is gone too'
    Assert ((Invoke-Silent "$new /SILENT") -eq 0) 'installed'
    New-Item -ItemType Directory $data | Out-Null
    Assert ((Invoke-Silent "$new /REMOVE /SILENT /DELETEDATA") -eq 0 -and -not (Test-Path $data)) 'the same without the window'
    Assert-Gone 'it is removed'
    Write-Host 'All of it works.'
}
finally {
    $env:TEMP, $env:TMP, $env:LUMEN_SAVES = $before
    if ($held) { $held.Close() }
    # Only what this run started and wrote, after a failure too.
    Get-Running | ForEach-Object { Stop-Process -Id $_.Id -Force; $_.WaitForExit(5000) | Out-Null }
    [Desk]::Close()
    Remove-Item $entry -Recurse -ErrorAction SilentlyContinue
    Remove-Item $startMenu, $desktop -ErrorAction SilentlyContinue
    if (Test-Path "$temp\$id setup log.txt") { Get-Content "$temp\$id setup log.txt" -Tail 30 }
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path $root) { Write-Warning "$root is still there." }
}
