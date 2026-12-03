# FOCUS-TAKING: moves the cursor, sends mouse and key events and sets the foreground window (see common.ps1).
# Refuses to run without -AllowFocus. Never run it while the machine is in use (a fullscreen game would lose its focus).
param([string]$Out = "ghost2.png", [switch]$Fixed, [switch]$AllowFocus)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
Add-Type -AssemblyName System.Drawing
$variants = @(
    @{ n = "shadow1 extend1"; e = @{ NUK_CHROME_SHADOW = "1"; NUK_CHROME_EXTEND = "1" } },
    @{ n = "shadow1 extend0"; e = @{ NUK_CHROME_SHADOW = "1"; NUK_CHROME_EXTEND = "0" } },
    @{ n = "shadow0 extend1"; e = @{ NUK_CHROME_SHADOW = "0"; NUK_CHROME_EXTEND = "1" } },
    @{ n = "shadow0 extend0"; e = @{ NUK_CHROME_SHADOW = "0"; NUK_CHROME_EXTEND = "0" } }
)
$extra = @(); if ($Fixed) { $extra = @("--fixed") }
$crops = @()
foreach ($v in $variants) {
    $p = Start-Example (@("--pos","300,200","--size","760,420","--app-id","nuk-ghost2") + $extra) $v.e
    try {
        $h = Find-Window $p; [W]::Topmost($h); Start-Sleep -Milliseconds 1500
        $c = [W]::ClientRectScreen($h)
        "{0}: style=0x{1:x}" -f $v.n, [W]::Style($h)
        $crops += [W]::Cap($c[0] + $c[2] - 160, $c[1], 160, 50)
    } finally { Stop-Example $p }
    Start-Sleep -Milliseconds 300
}
$s = 4
$dst = New-Object System.Drawing.Bitmap (160 * $s + 300), (56 * $s * $variants.Count)
$g = [System.Drawing.Graphics]::FromImage($dst); $g.Clear([System.Drawing.Color]::DimGray); $g.InterpolationMode = 'NearestNeighbor'; $g.PixelOffsetMode = 'Half'
$font = New-Object System.Drawing.Font "Segoe UI", 11
for ($i = 0; $i -lt $crops.Count; $i++) {
    $g.DrawImage($crops[$i], (New-Object System.Drawing.Rectangle 300, ($i * 56 * $s), (160 * $s), (50 * $s)), 0, 0, 160, 50, 'Pixel')
    $g.DrawString($variants[$i].n, $font, [System.Drawing.Brushes]::White, 6, ($i * 56 * $s + 10))
}
$g.Dispose(); $dst.Save((Join-Path $Scratch $Out), [System.Drawing.Imaging.ImageFormat]::Png); "saved $Out"
