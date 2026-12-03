# FOCUS-TAKING: moves the cursor, sends mouse and key events and sets the foreground window (see common.ps1).
# Refuses to run without -AllowFocus. Never run it while the machine is in use (a fullscreen game would lose its focus).
param([string]$Part = "all", [switch]$AllowFocus)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
Add-Type -AssemblyName System.Drawing

$state = Join-Path $Scratch "state-i.txt"; Remove-Item $state -ErrorAction SilentlyContinue
$p = Start-Example @("--pos","200,150","--size","760,420","--state-file",$state,"--app-id","nuk-interact","--quit-after","120000")
function St($k) { (Read-State $state)[$k] }
function Wait-State($k, $v, [int]$ms = 1500) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $ms) { if ((St $k) -eq $v) { return $true }; Start-Sleep -Milliseconds 25 }
    return ((St $k) -eq $v)
}
function Res($name, $ok, $detail = "") { "{0,-4} {1}  {2}" -f ($(if ($ok) { "PASS" } else { "FAIL" })), $name, $detail }

try {
    $h = Find-Window $p; if ($h -eq [IntPtr]::Zero) { "no window"; return }
    [W]::Topmost($h); Start-Sleep -Milliseconds 1500
    $f = [W]::Frame($h); $c = [W]::ClientRectScreen($h); $dpi = [W]::GetDpiForWindow($h) / 96.0
    $cw = [int](46 * $dpi); $th = [int](44 * $dpi)
    $right = $c[0] + $c[2]
    $maxX = $right - $cw - [int]($cw / 2); $minX = $maxX - $cw; $closeX = $maxX + $cw
    $ty = $c[1] + [int]($th / 2)
    "window frame=$($f -join ',') client=$($c -join ',') dpi=$dpi; max button centre ($maxX,$ty)"

    # --- hit test ---
    Res "WM_NCHITTEST max button = HTMAXBUTTON" ([W]::HitTest($h, $maxX, $ty) -eq 9) ("got " + [W]::HitTest($h, $maxX, $ty))
    Res "WM_NCHITTEST min = HTCLIENT, close = HTCLIENT" (([W]::HitTest($h, $minX, $ty) -eq 1) -and ([W]::HitTest($h, $closeX, $ty) -eq 1)) ""
    Res "top resize band over max button = not HTMAXBUTTON" ([W]::HitTest($h, $maxX, $c[1] + 2) -ne 9) ("got " + [W]::HitTest($h, $maxX, $c[1] + 2))

    # --- hover visuals and state ---
    [W]::SetCursorPos($c[0] + 300, $c[1] + 250) | Out-Null; Start-Sleep -Milliseconds 600
    $baseline = [W]::Cap($maxX - 22, $c[1] + 2, 12, 12)
    $b0 = [W]::Px($baseline, 4, 4)
    Res "state before hover: max_hover=false" ((St "max_hover") -eq "false") ""
    [W]::SetCursorPos($maxX, $ty) | Out-Null
    $ok = Wait-State "max_hover" "true" 1500
    Res "hover over max button reaches Slint (max_hover=true)" $ok ""
    Start-Sleep -Milliseconds 300
    $hov = [W]::Cap($maxX - 22, $c[1] + 2, 12, 12); $b1 = [W]::Px($hov, 4, 4)
    Res "max button fill changes on hover" (($b0 -join ',') -ne ($b1 -join ',')) ("idle $($b0 -join ',') -> hover $($b1 -join ',')")
    # snap layouts flyout: appears after the pointer rests on the button
    Start-Sleep -Milliseconds 1200
    $fl = [W]::Cap($maxX - 260, $c[1] + $th + 4, 520, 260)
    [W]::SetCursorPos($c[0] + 300, $c[1] + 250) | Out-Null; Start-Sleep -Milliseconds 1200
    $fl0 = [W]::Cap($maxX - 260, $c[1] + $th + 4, 520, 260)
    $diff = 0; for ($j = 0; $j -lt 260; $j += 3) { for ($i = 0; $i -lt 520; $i += 3) { $a = [W]::Px($fl, $i, $j); $b = [W]::Px($fl0, $i, $j); if ([math]::Abs($a[0] - $b[0]) + [math]::Abs($a[1] - $b[1]) + [math]::Abs($a[2] - $b[2]) -gt 24) { $diff++ } } }
    $fl.Save("$Shots\snap-flyout-hover.png", [System.Drawing.Imaging.ImageFormat]::Png); $fl0.Save("$Shots\snap-flyout-none.png", [System.Drawing.Imaging.ImageFormat]::Png)
    Res "snap layouts flyout appears (pixels below the button change)" ($diff -gt 300) "changed samples: $diff of $(87 * 87)"
    # leave to the client area: hover must clear (P-R3)
    [W]::SetCursorPos($maxX, $ty) | Out-Null; Start-Sleep -Milliseconds 400
    [W]::SetCursorPos($maxX - 20, $ty + 60) | Out-Null
    Res "P-R3 max -> client area: max_hover clears" (Wait-State "max_hover" "false" 1000) ""
    # max -> close button (a client area neighbour)
    [W]::SetCursorPos($maxX, $ty) | Out-Null; Wait-State "max_hover" "true" 1000 | Out-Null
    [W]::SetCursorPos($closeX, $ty) | Out-Null
    Res "P-R3 max -> close button: max_hover clears" (Wait-State "max_hover" "false" 1000) ""
    # client -> max and back quickly, five times
    $stale = 0
    for ($k = 0; $k -lt 5; $k++) { [W]::SetCursorPos($maxX, $ty) | Out-Null; Start-Sleep -Milliseconds 120; [W]::SetCursorPos($c[0] + 200, $ty + 80) | Out-Null; Start-Sleep -Milliseconds 250; if ((St "max_hover") -ne "false") { $stale++ } }
    Res "P-R3 repeated enter/leave leaves no stale hover" ($stale -eq 0) "stale=$stale"
    # window deactivation: nothing to do

    # --- click max: maximize / restore ---
    [W]::SetCursorPos($maxX, $ty) | Out-Null; Start-Sleep -Milliseconds 300
    [W]::Down($maxX, $ty); $pr = Wait-State "max_pressed" "true" 800
    Res "mouse down on max button: max_pressed=true" $pr ""
    [W]::Up()
    Res "click max button maximizes" (Wait-State "maximized" "true" 2000) "IsZoomed=$([W]::IsZoomed($h))"
    Start-Sleep -Milliseconds 600
    $cm = [W]::ClientRectScreen($h); $maxX2 = $cm[0] + $cm[2] - $cw - [int]($cw / 2)
    $m = [W]::Cap($cm[0], $cm[1], $cm[2], 120); $m.Save("$Shots\maximized.png", [System.Drawing.Imaging.ImageFormat]::Png); $m.Dispose()
    Res "max button still HTMAXBUTTON while maximized (even the top row)" (([W]::HitTest($h, $maxX2, $cm[1]) -eq 9) -and ([W]::HitTest($h, $maxX2, $cm[1] + [int]($th / 2)) -eq 9)) "client $($cm -join ',')"
    [W]::Click($maxX2, $cm[1] + [int]($th / 2))
    Res "click max button again restores" (Wait-State "maximized" "false" 2000) "IsZoomed=$([W]::IsZoomed($h))"
    Start-Sleep -Milliseconds 600
    $c = [W]::ClientRectScreen($h); $f = [W]::Frame($h)
    Res "restored to the original rectangle" (($f -join ',') -eq "200,150,760,420") ($f -join ',')

    # --- double-click the title: maximize, again: restore ---
    $dx = $c[0] + 420; $dy = $ty
    [W]::Click($dx, $dy); Start-Sleep -Milliseconds 80; [W]::Click($dx, $dy)
    Res "double-click on the title maximizes" (Wait-State "maximized" "true" 2000) ""
    Start-Sleep -Milliseconds 600
    $cm = [W]::ClientRectScreen($h); $dx = $cm[0] + 420; $dy = $cm[1] + [int]($th / 2)
    [W]::Click($dx, $dy); Start-Sleep -Milliseconds 80; [W]::Click($dx, $dy)
    Res "double-click again restores" (Wait-State "maximized" "false" 2000) ""
    Start-Sleep -Milliseconds 600

    # --- right-click: system menu ---
    $c = [W]::ClientRectScreen($h)
    [W]::RightClick($c[0] + 420, $ty); Start-Sleep -Milliseconds 700
    $menu = [W]::AllTop() | ? { [W]::Class($_) -eq "#32768" -and [W]::IsWindowVisible($_) }
    Res "right-click on the title opens a system menu (#32768)" ($menu.Count -gt 0) "menus: $($menu.Count)"
    if ($menu.Count -gt 0) { $mf = [W]::WinRect($menu[0]); [W]::Shot("$Shots\system-menu.png", $mf[0] - 20, $mf[1] - 20, $mf[2] + 40, $mf[3] + 40) }
    [W]::Key(0x1B, $true); [W]::Key(0x1B, $false); Start-Sleep -Milliseconds 500

    # --- drag ---
    $f0 = [W]::Frame($h)
    [W]::Down($c[0] + 300, $ty)
    foreach ($k in 1..12) { [W]::SetCursorPos($c[0] + 300 + $k * 8, $ty + $k * 5) | Out-Null; Start-Sleep -Milliseconds 20 }
    [W]::Up(); Start-Sleep -Milliseconds 500
    $f1 = [W]::Frame($h)
    Res "drag on the title moves the window" (($f1[0] - $f0[0]) -ge 80 -and ($f1[1] - $f0[1]) -ge 50) "moved by $($f1[0] - $f0[0]),$($f1[1] - $f0[1])"
    # back
    $c = [W]::ClientRectScreen($h); [W]::Down($c[0] + 300, $ty + ($f1[1] - $f0[1]))
    foreach ($k in 1..12) { [W]::SetCursorPos($c[0] + 300 - $k * 8, $ty + ($f1[1] - $f0[1]) - $k * 5) | Out-Null; Start-Sleep -Milliseconds 20 }
    [W]::Up(); Start-Sleep -Milliseconds 500

    # --- resize from all edges ---
    $f = [W]::Frame($h); $c = [W]::ClientRectScreen($h)
    function Drag($x0, $y0, $dx2, $dy2) { [W]::Down($x0, $y0); foreach ($k in 1..10) { [W]::SetCursorPos($x0 + [int]($dx2 * $k / 10), $y0 + [int]($dy2 * $k / 10)) | Out-Null; Start-Sleep -Milliseconds 20 }; [W]::Up(); Start-Sleep -Milliseconds 400 }
    $cases = @(
        @("right edge",  ($f[0] + $f[2] - 3), ($f[1] + 200), 60, 0),
        @("bottom edge", ($f[0] + 300), ($f[1] + $f[3] - 3), 0, 40),
        @("left edge",   ($f[0] + 2), ($f[1] + 200), -50, 0),
        @("top edge",    ($f[0] + 300), ($f[1] + 3), 0, -30),
        @("bottom-right corner", ($f[0] + $f[2] - 3), ($f[1] + $f[3] - 3), 40, 40),
        @("top-left corner", ($f[0] + 3), ($f[1] + 3), -30, -20)
    )
    foreach ($cs in $cases) {
        $fb = [W]::Frame($h)
        # recompute the start point from the current frame
        $x0 = $cs[1]; $y0 = $cs[2]
        switch ($cs[0]) {
            "right edge" { $x0 = $fb[0] + $fb[2] - 3; $y0 = $fb[1] + 200 }
            "bottom edge" { $x0 = $fb[0] + 300; $y0 = $fb[1] + $fb[3] - 3 }
            "left edge" { $x0 = $fb[0] + 2; $y0 = $fb[1] + 200 }
            "top edge" { $x0 = $fb[0] + 300; $y0 = $fb[1] + 3 }
            "bottom-right corner" { $x0 = $fb[0] + $fb[2] - 3; $y0 = $fb[1] + $fb[3] - 3 }
            "top-left corner" { $x0 = $fb[0] + 3; $y0 = $fb[1] + 3 }
        }
        Drag $x0 $y0 $cs[3] $cs[4]
        $fa = [W]::Frame($h)
        $dw = $fa[2] - $fb[2]; $dh = $fa[3] - $fb[3]
        Res "resize from the $($cs[0])" (($dw -ne 0) -or ($dh -ne 0)) ("size change $dw x $dh, origin change $($fa[0] - $fb[0]),$($fa[1] - $fb[1])")
    }

    # --- Alt+Space ---
    [W]::SetCursorPos($c[0] + 300, $c[1] + 250) | Out-Null
    [W]::Click($c[0] + 300, $c[1] + 250); Start-Sleep -Milliseconds 300
    [W]::Key(0x12, $true); [W]::Key(0x20, $true); [W]::Key(0x20, $false); [W]::Key(0x12, $false); Start-Sleep -Milliseconds 700
    $menu = [W]::AllTop() | ? { [W]::Class($_) -eq "#32768" -and [W]::IsWindowVisible($_) }
    Res "[U] Alt+Space opens the system menu" ($menu.Count -gt 0) "menus: $($menu.Count)"
    [W]::Key(0x1B, $true); [W]::Key(0x1B, $false); Start-Sleep -Milliseconds 300
} finally { Stop-Example $p }
