# FOCUS-TAKING: moves the cursor, sends mouse and key events and sets the foreground window (see common.ps1).
# Refuses to run without -AllowFocus. Never run it while the machine is in use (a fullscreen game would lose its focus).
param([string]$Only = "", [switch]$AllowFocus)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
Add-Type -AssemblyName System.Drawing

function Zoom($srcBmp, $x, $y, $w, $h, $scale, $path) {
    $dst = New-Object System.Drawing.Bitmap ($w * $scale), ($h * $scale)
    $g = [System.Drawing.Graphics]::FromImage($dst)
    $g.InterpolationMode = 'NearestNeighbor'; $g.PixelOffsetMode = 'Half'
    $g.DrawImage($srcBmp, (New-Object System.Drawing.Rectangle 0, 0, ($w * $scale), ($h * $scale)), $x, $y, $w, $h, 'Pixel')
    $g.Dispose(); $dst.Save($path, [System.Drawing.Imaging.ImageFormat]::Png); $dst.Dispose()
}

function Hex($px) { '#{0:x2}{1:x2}{2:x2}' -f $px[0], $px[1], $px[2] }

function Capture-Variant([string]$name, [string[]]$args2, [hashtable]$env2 = @{}) {
    $state = Join-Path $Scratch "state-$name.txt"; Remove-Item $state -ErrorAction SilentlyContinue
    $a = @("--pos","200,150","--size","760,420","--state-file",$state,"--app-id","nuk-look-$name") + $args2
    $p = Start-Example $a $env2
    try {
        $h = Find-Window $p
        if ($h -eq [IntPtr]::Zero) { "$name : NO WINDOW"; return }
        [W]::Topmost($h)
        Start-Sleep -Milliseconds 1500
        $f = [W]::Frame($h); $c = [W]::ClientRectScreen($h)
        $pad = 40
        $bmp = [W]::Cap($f[0] - $pad, $f[1] - $pad, $f[2] + 2 * $pad, $f[3] + 2 * $pad)
        $bmp.Save("$Shots\look-$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
        # px offsets of the window inside the capture
        $ox = $pad; $oy = $pad
        # top-left corner zoom (24x24 around the corner), 12x
        Zoom $bmp ($ox - 6) ($oy - 6) 24 24 12 "$Shots\look-$name-corner-tl.png"
        # top edge zoom, 40x14 at the middle of the title bar
        Zoom $bmp ($ox + 420) ($oy - 6) 40 16 12 "$Shots\look-$name-topedge.png"
        $mx = $ox + 380
        $col = for ($y = -3; $y -le 4; $y++) { "y{0}={1}" -f $y, (Hex ([W]::Px($bmp, $mx, $oy + $y))) }
        $my2 = $oy + 250
        $lcol = for ($x = -3; $x -le 4; $x++) { "x{0}={1}" -f $x, (Hex ([W]::Px($bmp, $ox + $x, $my2))) }
        $blank = [W]::Mean($bmp, $ox + 300, $oy + 300, 40, 40)
        # variance of the blank interior: Mica is smooth, see-through shows content
        $vals = for ($j = 280; $j -lt 400; $j += 4) { for ($i = 200; $i -lt 700; $i += 4) { $q = [W]::Px($bmp, $ox + $i, $oy + $j); ($q[0] + $q[1] + $q[2]) / 3 } }
        $avg = ($vals | Measure-Object -Average).Average
        $sd = [math]::Sqrt((($vals | ForEach-Object { ($_ - $avg) * ($_ - $avg) }) | Measure-Object -Average).Average)
        $corner = for ($d = 0; $d -le 9; $d++) { "({0},{0})={1}" -f $d, (Hex ([W]::Px($bmp, $ox + $d, $oy + $d))) }
        $outside = Hex ([W]::Px($bmp, 4, 4))
        "{0}: frame={1} client={2}" -f $name, ($f -join ','), ($c -join ',')
        "   interior mean=({0:N0},{1:N0},{2:N0}) lum-sd={3:N2}   outside={4}" -f $blank[0], $blank[1], $blank[2], $sd, $outside
        "   top edge column: " + ($col -join ' ')
        "   left edge row   : " + ($lcol -join ' ')
        "   diagonal from corner: " + ($corner -join ' ')
        $bmp.Dispose()
    } finally { Stop-Example $p }
}

$variants = @(
    @{ n = "default-dark"; a = @(); e = @{} },
    @{ n = "default-light"; a = @("--light"); e = @{} },
    @{ n = "dark-mica-shadow1-extend1"; a = @(); e = @{ NUK_CHROME_SHADOW = "1"; NUK_CHROME_EXTEND = "1" } },
    @{ n = "dark-mica-shadow1-extend0"; a = @(); e = @{ NUK_CHROME_SHADOW = "1"; NUK_CHROME_EXTEND = "0" } },
    @{ n = "dark-mica-shadow0-extend1"; a = @(); e = @{ NUK_CHROME_SHADOW = "0"; NUK_CHROME_EXTEND = "1" } },
    @{ n = "dark-mica-shadow0-extend0"; a = @(); e = @{ NUK_CHROME_SHADOW = "0"; NUK_CHROME_EXTEND = "0" } },
    @{ n = "light-mica"; a = @("--light"); e = @{} },
    @{ n = "dark-none"; a = @("--backdrop","none"); e = @{} },
    @{ n = "dark-acrylic"; a = @("--backdrop","acrylic"); e = @{} },
    @{ n = "dark-mica-alt"; a = @("--backdrop","mica-alt"); e = @{} }
)
foreach ($v in $variants) { if ($Only -eq "" -or $v.n -like $Only) { Capture-Variant $v.n $v.a $v.e } }
