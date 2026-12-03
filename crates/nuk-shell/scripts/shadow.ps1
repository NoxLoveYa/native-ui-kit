# FOCUS-TAKING: moves the cursor, sends mouse and key events and sets the foreground window (see common.ps1).
# Refuses to run without -AllowFocus. Never run it while the machine is in use (a fullscreen game would lose its focus).
param([switch]$Fixed, [switch]$AllowFocus)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$extra = @(); if ($Fixed) { $extra = @("--fixed") }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
function RingLum($bmp, $x0, $y0, $w, $h) {
    $sum = 0.0; $n = 0
    for ($j = $y0; $j -lt $y0 + $h; $j += 1) { for ($i = $x0; $i -lt $x0 + $w; $i += 8) { $q = [W]::Px($bmp, $i, $j); $sum += ($q[0] + $q[1] + $q[2]) / 3.0; $n++ } }
    return $sum / $n
}
# a white topmost form behind the example, so a shadow shows as darkening
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'; $form.StartPosition = 'Manual'; $form.BackColor = [System.Drawing.Color]::White
$form.Bounds = New-Object System.Drawing.Rectangle 60, 60, 900, 560; $form.TopMost = $true; $form.ShowInTaskbar = $false
$form.Show(); [System.Windows.Forms.Application]::DoEvents()
try {
    foreach ($cb in @(@("1","1"), @("1","0"), @("0","1"), @("0","0"))) {
        $name = "shadow$($cb[0])-extend$($cb[1])"
        $p = Start-Example (@("--pos","200,150","--size","600,350","--app-id","nuk-sh-$name") + $extra) @{ NUK_CHROME_SHADOW = $cb[0]; NUK_CHROME_EXTEND = $cb[1] }
        try {
            $h = Find-Window $p; Start-Sleep -Milliseconds 1200; [W]::Topmost($h); Start-Sleep -Milliseconds 500
            $f = [W]::Frame($h)
            $bmp = [W]::Cap(60, 60, 900, 560)
            # rows below the window (window bottom at f.y+f.h, form origin 60,60)
            $bot = $f[1] + $f[3] - 60
            $lum = for ($d = 0; $d -le 24; $d += 3) { "{0}={1:N0}" -f $d, (RingLum $bmp (200 - 60 + 40) ($bot + $d) 400 1) }
            "{0}: lum below the bottom edge by px: {1}" -f $name, ($lum -join ' ')
            $bmp.Save("$Shots\shadow-$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
            $bmp.Dispose()
        } finally { Stop-Example $p }
    }
} finally { $form.Close() }
