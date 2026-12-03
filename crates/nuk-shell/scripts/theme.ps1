# FOCUS-TAKING: moves the cursor, sends mouse and key events and sets the foreground window (see common.ps1).
# Refuses to run without -AllowFocus. Never run it while the machine is in use (a fullscreen game would lose its focus).
param([switch]$AllowFocus)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
function Res($name, $ok, $detail = "") { "{0,-4} {1}  {2}" -f ($(if ($ok) { "PASS" } else { "FAIL" })), $name, $detail }
function Attrs($h) { "dark(20)={0} backdrop(38)={1} corner(33)={2}" -f [W]::DwmInt($h, 20), [W]::DwmInt($h, 38), [W]::DwmInt($h, 33) }

foreach ($case in @(@("dark", @()), @("light", @("--light")), @("acrylic", @("--backdrop","acrylic")), @("mica-alt", @("--backdrop","mica-alt")), @("none", @("--backdrop","none")))) {
    $p = Start-Example (@("--pos","200,150","--app-id","nuk-attr-$($case[0])") + $case[1])
    try { $h = Find-Window $p; Start-Sleep -Milliseconds 1200; "{0,-8} {1}" -f $case[0], (Attrs $h) } finally { Stop-Example $p }
}

# live switch with the Theme button: attributes and colours follow
$st = Join-Path $Scratch "state-theme.txt"
$p = Start-Example @("--pos","200,150","--size","760,420","--app-id","nuk-live","--quit-after","60000")
try {
    $h = Find-Window $p; [W]::Topmost($h); Start-Sleep -Milliseconds 1500
    $c = [W]::ClientRectScreen($h)
    $before = [W]::Cap($c[0] + 300, $c[1] + 300, 40, 40); $m0 = [W]::Mean($before, 0, 0, 40, 40)
    "before: $(Attrs $h)  interior=($([int]$m0[0]),$([int]$m0[1]),$([int]$m0[2]))"
    $x = $c[0] + $c[2] - 138 - 12 - 48; $y = $c[1] + 22
    $sw = [Diagnostics.Stopwatch]::StartNew()
    [W]::Click($x, $y)
    $ok = $false
    while ($sw.ElapsedMilliseconds -lt 2000) { $b = [W]::Cap($c[0] + 300, $c[1] + 300, 40, 40); $m = [W]::Mean($b, 0, 0, 40, 40); $b.Dispose(); if ($m[0] -gt 200) { $ok = $true; break }; Start-Sleep -Milliseconds 20 }
    Res "Theme button switches to light live" $ok "after $($sw.ElapsedMilliseconds) ms (click included), interior=($([int]$m[0]),$([int]$m[1]),$([int]$m[2]))"
    Start-Sleep -Milliseconds 500
    "after:  $(Attrs $h)"
    Res "DWM dark attribute follows the theme (20: 1 -> 0)" ([W]::DwmInt($h, 20) -eq 0) ""
    [W]::Click($x, $y); Start-Sleep -Milliseconds 800
    "back:   $(Attrs $h)"
    Res "and back to dark (20 = 1)" ([W]::DwmInt($h, 20) -eq 1) ""
} finally { Stop-Example $p }
