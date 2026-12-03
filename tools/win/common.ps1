# Helpers shared by the two script sets of the repo: gallery/scripts (quiet, never take the focus) and
# crates/nuk-shell/scripts (take the focus, need -AllowFocus). Dot-source it:
#   . (Join-Path $Root "tools\win\common.ps1")
# The Win32 helpers live in W.Read.cs (reads only) and W.Input.cs (cursor, keys, foreground, screen capture); see their headers.
$script:WinToolsDir = Split-Path -Parent $MyInvocation.MyCommand.Path

# Compile the `W` class. Reads only by default: a script that is not allowed to take the focus never gets the means to.
# -WithInput adds the focus-taking half (and System.Drawing). One compile per PowerShell session.
function Import-WinTools([switch]$WithInput) {
    if ('W' -as [type]) { return }
    $files = @(Join-Path $script:WinToolsDir "W.Read.cs")
    if ($WithInput) {
        Add-Type -ReferencedAssemblies System.Drawing -Path ($files + (Join-Path $script:WinToolsDir "W.Input.cs"))
    } else {
        Add-Type -Path $files
    }
    [W]::Init()
}

# One argument as `CommandLineToArgvW` (the MSVC runtime, .NET, Rust's std) reads it back: quoted when it is empty or has
# white space or a quote; backslashes before a quote, and before the closing quote, are doubled.
function Format-CommandLineArg([string]$Arg) {
    if ($Arg -ne '' -and $Arg -notmatch '[\s"]') { return $Arg }
    $q = [regex]::Replace($Arg, '(\\*)"', '$1$1\"')
    $q = [regex]::Replace($q, '(\\+)$', '$1$1')
    return '"' + $q + '"'
}

function Join-CommandLine([string[]]$ArgList) {
    return (@($ArgList) | ForEach-Object { Format-CommandLineArg $_ }) -join ' '
}

# A ProcessStartInfo for a child without a console window (a console window would cover the window under test), no
# shell, the arguments quoted by Join-CommandLine, and the environment variables of $Env added. The caller sets the
# redirections it needs.
function New-HiddenProcessInfo([string]$Exe, [string[]]$ArgList = @(), [hashtable]$Env = @{ }) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.Arguments = Join-CommandLine $ArgList
    foreach ($k in $Env.Keys) { $psi.EnvironmentVariables[$k] = [string]$Env[$k] }
    return $psi
}

# For scripts that move the cursor, press keys or take the foreground: stop unless the caller passed -AllowFocus.
function Assert-AllowFocus([bool]$Allowed, [string]$ScriptName) {
    if ($Allowed) { return }
    # `throw`, not `exit`: this runs inside a dot-sourced file, where `exit` would only end that file and let the
    # calling script go on.
    throw @"
$ScriptName takes the focus: it moves the mouse cursor, sends mouse and key events and sets the foreground window.
Do not run it while the machine is in use (a fullscreen game loses its focus). Run it only when nobody is at the
keyboard, and say so with -AllowFocus. The quiet checks that never take the focus are in gallery\scripts.
"@
}
