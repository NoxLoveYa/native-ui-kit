<#
.SYNOPSIS
Installs, updates and removes a test app for real, with the window and without.

It needs a signed-in desktop session. In a session of ssh, of a service or of a build queue no window is ever shown, and
it stops at the start.

The windows open on a desktop of their own, never on yours, and get their keys as messages. Everything is in a new
folder in the temporary folder, but for what an installation writes: the uninstall entry, the Start menu and a desktop
shortcut, all under the name "NUK Setup Test". Libraries that are none lie beside the setup: Windows would refuse to
start a program that loads one of them.

What it does with shortcuts that are not its own, with a folder of the app that became a link and with folders it can't
look at is checked with a third setup, whose desktop and Start menu are folders in the temporary folder. Its AppId is a
GUID in braces, as the wizard of Inno Setup makes them.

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
if (-not [Environment]::UserInteractive) {
    throw 'test.ps1 needs a signed-in desktop session. This one shows no window, as in ssh, a service or a build queue.'
}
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
    [DllImport("kernel32", CharSet = CharSet.Unicode)]
    public static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFileW(string file, uint access, uint share, IntPtr security, uint creation, uint flags, IntPtr template);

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
# That of the third setup.
$braced = '{6F1C0F4E-2C55-4B6B-9C51-6E0D9B1A7C33}'
$name = 'NUK Setup Test'
# The long path, not what TEMP may say: Windows writes it like that into a shortcut.
$root = "$env:LOCALAPPDATA\Temp\nuk-setup-test-$PID"
# A letter outside the code page of Windows: the shortcut must still be recognised.
$app = "$root\app $([char]0x3A9)"
$data = "$root\roaming\data"
$temp = "$root\temp"
$entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\${id}_is1"
$bracedEntry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\${braced}_is1"
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) "$name.lnk"
# Those of the third setup.
$otherDesktop = "$root\desktop\$name.lnk"
$otherMenu = "$root\programs\$name.lnk"
# A folder of the app below another, with what Pascal Script and a command line could trip over.
$sub = "$app\parts\lumen's licences"
$outside = "$root\outside"
if ((Test-Path $entry) -or (Test-Path $bracedEntry)) { throw "$name is installed already: remove it first." }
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
# -Said: the file for what it writes about why it failed.
function Invoke-Silent([string]$Line, [string]$Said) {
    if ($Said) { $Line = "cmd /s /c `"$Line 2> `"$Said`"`"" }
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
# The AppUserModelID of a shortcut, or ''.
function Get-ShortcutId([string]$Link) {
    $folder = (New-Object -ComObject Shell.Application).NameSpace((Split-Path $Link))
    [string]$folder.ParseName((Split-Path $Link -Leaf)).ExtendedProperty('System.AppUserModel.ID')
}

# The third setup, without its window.
function Install([string]$Tasks) { Assert ((Invoke-Silent "$third /SILENT /TASKS=$Tasks") -eq 0) "installed, switches: $Tasks" }
function Uninstall([string]$Arguments, [int]$Code = 0) {
    $ended = Invoke-Silent "$third /REMOVE /SILENT $Arguments"
    Assert ($ended -eq $Code -and -not (Test-Path $app) -and -not (Test-Path $entry)) "it is removed, exit $ended $Arguments"
}
# Update and removal both end with 1, change nothing and say this.
function Assert-Stops([string]$What, [string]$Why) {
    $theirs = Get-Bytes "$outside\lumen.txt"
    foreach ($arguments in '/TASKS=', '/REMOVE') {
        $ended = Invoke-Silent "$third /SILENT $arguments" -Said "$root\said.txt"
        Assert ($ended -eq 1 -and (Get-Bytes "$outside\lumen.txt") -ceq $theirs -and (Test-Path $entry) -and
            (Test-Path "$app\lumen.exe")) "$What stops $arguments, exit $ended"
        Assert ([string](Get-Content "$root\said.txt" -Raw) -match $Why) 'and it says why'
    }
}
function New-Foreign([string]$At) {
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($At)
    $shortcut.TargetPath = "$env:SystemRoot\notepad.exe"
    $shortcut.Save()
}
function Get-Bytes([string]$File) { if (Test-Path $File) { [Convert]::ToBase64String([IO.File]::ReadAllBytes($File)) } }
function Get-Both([string]$Extension) { $otherDesktop, $otherMenu | ForEach-Object { Get-Bytes ($_ -replace 'lnk$', $Extension) } }
# In place of the folder of the app, a junction to somebody else's file of the same name.
function New-Link {
    # Not Remove-Item: on a link it deletes what the link leads to.
    if (Test-Path $sub) { [IO.Directory]::Delete($sub, $true) }
    New-Item -ItemType Directory -Force $outside | Out-Null
    Set-Content "$outside\lumen.txt" "somebody else's"
    New-Item -ItemType Junction -Force $sub -Target $outside | Out-Null
}
# Refuses this user one right on a folder or a link. Allow takes all of it back, in the same order: a folder that can be
# listed again lets the link in it be changed.
$me = [Security.Principal.WindowsIdentity]::GetCurrent().Name
$denied = [Collections.Generic.List[string]]::new()
function Deny([string]$At, [string]$Right) {
    icacls $At /deny "${me}:($Right)" /L | Out-Null
    if ($LASTEXITCODE) { throw "$Right could not be refused on $At" }
    $denied.Add($At)
}
function Allow {
    foreach ($at in $denied) {
        if (-not (Test-Path -LiteralPath $at)) { continue }
        icacls $at /remove:d $me /L | Out-Null
        if ($LASTEXITCODE) { Write-Warning "$at is still refused." }
    }
    $denied.Clear()
}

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
    # The third one: the same scripts, but for the folders of its shortcuts. Without the guard of newer Inno Setup, which
    # follows no junction made without admin rights: the links here would test that guard, not window.iss. So it stands
    # for Windows before 22H2, and for a junction an administrator made.
    $iss = [IO.File]::ReadAllText("$PSScriptRoot\setup.iss").Replace('{autodesktop}', "$root\desktop").
        Replace('{autoprograms}', "$root\programs").Replace('"window.iss"', "`"$PSScriptRoot\window.iss`"").
        Replace('[Setup]', "[Setup]`r`nRedirectionGuard=no")
    [IO.File]::WriteAllText("$root\setup.iss", $iss, [Text.UTF8Encoding]::new($true))
    $give.App = "$root\braced.iss"
    $text = [IO.File]::ReadAllText("$root\app.iss").Replace("#define AppId `"$id`"", "#define AppId `"$braced`"")
    [IO.File]::WriteAllText($give.App, $text, [Text.UTF8Encoding]::new($true))
    New-Item -ItemType Directory "$root\desktop", "$root\programs", "$root\small\parts\lumen's licences" | Out-Null
    Set-Content "$root\small\lumen.exe" 'stands for the program'
    Set-Content "$root\small\parts\lumen's licences\lumen.txt" 'stands for a licence'
    & "$PSScriptRoot\build.ps1" @give -Version 1.2.0 -Stage "$root\small" -Script "$root\setup.iss"
    $third = "`"$root\downloads\NUK-Setup-Test-Setup-1.2.0.exe`""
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
    Assert ((Get-ShortcutId $startMenu) -ceq $id) 'its shortcut has the AppId as its AppUserModelID'
    Assert (-not (Test-Path $desktop)) 'without the desktop shortcut'
    $uninstall = (Get-ItemProperty $entry).UninstallString
    Assert ($uninstall -eq "`"$app\uninstall.exe`" /REMOVE") 'Windows removes it with the window'
    $env:LUMEN_SAVES = 3000
    Press Enter 'the app starts' { Get-Running | Where-Object Path -eq "$app\lumen.exe" }
    Wait-For 'the window closes' { $null -ne [Desk]::Ended($window) }
    Assert ([Desk]::Ended($window) -eq 0) 'Enter starts the app and closes the window'
    New-Item -ItemType Directory -Force $data | Out-Null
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

    # From here on it is the third setup.
    $id, $entry = $braced, $bracedEntry
    Write-Host 'An AppId in braces'
    Install 'desktopicon'
    Assert ((Get-Version) -eq '1.2.0' -and
        (Get-ItemProperty $entry).UninstallString -eq "`"$app\uninstall.exe`" /REMOVE") 'the entry of the braced id is its'
    Assert ((Test-Path $otherDesktop) -and (Test-Path $otherMenu)) 'both shortcuts are made'
    Assert ((Get-ShortcutId $otherDesktop) -ceq '' -and (Get-ShortcutId $otherMenu) -ceq '') 'with no AppUserModelID'
    Install ''
    Assert (-not (Test-Path $otherDesktop) -and (Test-Path $otherMenu)) 'an update takes the switch off'
    Uninstall
    Assert (-not (Test-Path $otherMenu)) 'and the shortcut goes with it'

    Write-Host 'Shortcuts that are not its own'
    New-Foreign $otherDesktop
    New-Foreign $otherMenu
    $theirs = Get-Both 'lnk'
    Install 'desktopicon'
    Assert ("$(Get-Both 'lnk')" -ceq "$theirs") 'installing leaves those that lead elsewhere'
    Uninstall
    Assert ("$(Get-Both 'lnk')" -ceq "$theirs") 'and so does removing'
    Remove-Item $otherDesktop, $otherMenu
    Install 'desktopicon'
    Assert ((Test-Path $otherDesktop) -and (Test-Path $otherMenu)) 'its own are made'
    New-Foreign $otherDesktop
    New-Foreign $otherMenu
    $theirs = Get-Both 'lnk'
    Install ''
    Assert ("$(Get-Both 'lnk')" -ceq "$theirs") 'ones that took their place stay when the switch goes off'
    Uninstall
    Assert ("$(Get-Both 'lnk')" -ceq "$theirs") 'and when it is removed'
    Remove-Item $otherDesktop, $otherMenu
    foreach ($link in $otherDesktop, $otherMenu) {
        Set-Content ($link -replace 'lnk$', 'url') "[InternetShortcut]`r`nURL=https://example.com/"
    }
    $theirs = Get-Both 'url'
    Install 'desktopicon'
    Assert ("$(Get-Both 'url')" -ceq "$theirs" -and -not (Test-Path $otherDesktop) -and -not (Test-Path $otherMenu)) `
        'internet shortcuts of the name stay, alone'
    Uninstall
    Assert ("$(Get-Both 'url')" -ceq "$theirs") 'also when it is removed'

    Write-Host 'A folder of the app that is a link'
    Install ''
    New-Link
    $theirs = Get-Bytes "$outside\lumen.txt"
    Install ''
    Assert ((Get-Bytes "$outside\lumen.txt") -ceq $theirs) 'an update leaves what is behind it'
    Assert ((Test-Path "$sub\lumen.txt") -and -not ((Get-Item $sub).Attributes -band [IO.FileAttributes]::ReparsePoint)) `
        'and makes the folder itself'
    New-Link
    Uninstall
    Assert ((Get-Bytes "$outside\lumen.txt") -ceq $theirs) 'removing leaves what is behind it'

    Install ''
    New-Link
    # The link itself, not what it leads to, held so that nobody may delete it.
    $held = [Desk]::CreateFileW($sub, 1, 3, [IntPtr]::Zero, 3, 0x02200000, [IntPtr]::Zero)
    if ($held.IsInvalid) { throw 'The link could not be held.' }
    Assert-Stops "a link that can't be removed" 'is a link that can.t be removed'
    $held.Close()
    Uninstall
    Assert ((Get-Bytes "$outside\lumen.txt") -ceq $theirs) 'and once it is free, what is behind it still stays'

    # Windows refuses to list the folder above, while what is in it still opens by name. Removing, as Inno Setup itself
    # can't update in such a folder.
    Install ''
    New-Link
    Deny (Split-Path $sub) 'RD'
    Uninstall
    Allow
    Assert ((Get-Bytes "$outside\lumen.txt") -ceq $theirs) "a link is seen where the folder above it can't be listed"
    # And Windows refuses to say what the link itself is.
    Install ''
    New-Link
    Deny (Split-Path $sub) 'RD'
    Deny $sub 'RA'
    Assert-Stops "a folder that can't be looked at" 'let setup check .*licences'
    Allow
    Uninstall
    Assert ((Get-Bytes "$outside\lumen.txt") -ceq $theirs) 'and once it can be looked at, what is behind it still stays'
    Remove-Item "$temp\$id setup log.txt"

    Write-Host 'A data folder that is a link, has one, or can not be looked at'
    New-Item -ItemType Directory -Force "$root\elsewhere", (Split-Path $data) | Out-Null
    Set-Content "$root\elsewhere\scene.txt" 'mine'
    New-Item -ItemType Junction $data -Target "$root\elsewhere" | Out-Null
    Install ''
    # Also where the folder above it can't be listed.
    Deny (Split-Path $data) 'RD'
    Uninstall '/DELETEDATA' 4
    Allow
    Assert (Test-Path "$root\elsewhere\scene.txt") 'a data folder that is a link stays, with what is behind it'
    [IO.Directory]::Delete($data)
    New-Item -ItemType Directory $data | Out-Null
    New-Item -ItemType Junction "$data\linked" -Target "$root\elsewhere" | Out-Null
    Set-Content "$data\own.txt" 'mine'
    Install ''
    Uninstall '/DELETEDATA' 4
    Assert ((Test-Path "$root\elsewhere\scene.txt") -and -not (Test-Path "$data\own.txt")) `
        'a link in the data folder stays, the rest goes'
    [IO.Directory]::Delete("$data\linked")
    Set-Content "$data\own.txt" 'mine'
    Install ''
    Deny (Split-Path $data) 'RD'
    Deny $data 'RA'
    Uninstall '/DELETEDATA' 4
    Allow
    Assert (Test-Path "$data\own.txt") "a data folder that can't be looked at is kept, and the exit code says so"
    Assert-Gone 'it is removed'
    Write-Host 'All of it works.'
}
finally {
    $env:TEMP, $env:TMP, $env:LUMEN_SAVES = $before
    if ($held) { $held.Close() }
    # Before anything is deleted: a folder that is still refused can't be.
    Allow
    # Only what this run started and wrote, after a failure too.
    Get-Running | ForEach-Object { Stop-Process -Id $_.Id -Force; $_.WaitForExit(5000) | Out-Null }
    [Desk]::Close()
    Remove-Item $entry, $bracedEntry -Recurse -ErrorAction SilentlyContinue
    Remove-Item $startMenu, $desktop -ErrorAction SilentlyContinue
    if (Test-Path "$temp\$id setup log.txt") { Get-Content "$temp\$id setup log.txt" -Tail 30 }
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path $root) { Write-Warning "$root is still there." }
}
