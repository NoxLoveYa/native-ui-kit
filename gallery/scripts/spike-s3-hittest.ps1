# HIG redesign WP1, spike S3: the title bar's hit test with the v2 bar (48 px high, a sidebar header and a toolbar group in it).
# Sends WM_NCHITTEST to the quiet gallery window (a pure query: no input is injected, the cursor does not move, no focus API is
# called; the Win32 hit test is asked "what is at this screen point?" and answers) and checks:
#   - HTMAXBUTTON (9) over the maximize button only: x in [W - 2 cw, W - cw), y in [6 px band, titlebar) (the snap layouts flyout
#     hangs on it), with cw = 46 and the bar 48 logical px high: the last row (47) is in, row 48 is out;
#   - HTCLIENT (1) everywhere else in the bar: the sidebar header, the toolbar group, the gaps (Slint handles the clicks and the
#     drag through WindowMoveArea), and the minimize and close buttons;
#   - HTCLIENT just under the bar.
# The drag on the gaps is the testing-backend check SK3 (a press in a gap reaches the drag area, a press on a toolbar button does not).
# The snap flyout itself (hover over the maximize button) is an owner check.
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script spike-s3-hittest.ps1
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# A query only: WM_NCHITTEST. (tools\win\W.Input.cs has the same call next to input injection; it is not loaded here.)
Add-Type -Namespace Nuk -Name NcHit -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern System.IntPtr SendMessage(System.IntPtr h, uint msg, System.IntPtr w, System.IntPtr l);
public static int Hit(System.IntPtr h, int sx, int sy) {
    long lp = ((long)(ushort)(short)sy << 16) | (long)(ushort)(short)sx;
    return (int)SendMessage(h, 0x84, System.IntPtr.Zero, new System.IntPtr(lp)).ToInt64();
}
'@

$log = Join-Path $Scratch "spike-s3-hittest.log"
$p = Start-Gallery @("--page", "button", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 60000 }
try {
    $h = Wait-MainWindow $p
    Check "main window opens" ($h -ne [IntPtr]::Zero)
    Start-Sleep -Milliseconds 800
    $c = [W]::ClientRectScreen($h)          # x, y, w, h in physical px
    $dpi = [W]::GetDpiForWindow($h) / 96.0
    $cw = [int][math]::Round(46 * $dpi); $th = [int][math]::Round(48 * $dpi); $band = [int][math]::Round(6 * $dpi)
    $cx0 = $c[0]; $cy0 = $c[1]; $W = $c[2]
    "client=$($c -join ',') dpi=$dpi  caption button $cw px, bar $th px, band $band px"
    function Hit([int]$x, [int]$y) { return [Nuk.NcHit]::Hit($h, $cx0 + $x, $cy0 + $y) }

    $ymid = [int](($band + $th) / 2)
    # the maximize button: its own rows and columns
    Check "maximize button centre = HTMAXBUTTON" ((Hit ($W - [int]($cw * 1.5)) $ymid) -eq 9) ("got " + (Hit ($W - [int]($cw * 1.5)) $ymid))
    Check "maximize button, first column = HTMAXBUTTON" ((Hit ($W - 2 * $cw) $ymid) -eq 9)
    Check "maximize button, last column = HTMAXBUTTON" ((Hit ($W - $cw - 1) $ymid) -eq 9)
    Check "maximize button, last row of the 48 px bar = HTMAXBUTTON" ((Hit ($W - [int]($cw * 1.5)) ($th - 1)) -eq 9) ("got " + (Hit ($W - [int]($cw * 1.5)) ($th - 1)))
    Check "under the bar, over the maximize button = HTCLIENT" ((Hit ($W - [int]($cw * 1.5)) $th) -eq 1) ("got " + (Hit ($W - [int]($cw * 1.5)) $th))
    Check "left of the maximize button (the minimize button) = HTCLIENT" ((Hit ($W - 2 * $cw - 1) $ymid) -eq 1) ("got " + (Hit ($W - 2 * $cw - 1) $ymid))
    Check "close button = HTCLIENT" ((Hit ($W - [int]($cw / 2)) $ymid) -eq 1) ("got " + (Hit ($W - [int]($cw / 2)) $ymid))

    # the whole bar: one scan along the middle of the bar; HTMAXBUTTON exactly over [W - 2 cw, W - cw), HTCLIENT everywhere else
    $bad = @(); $maxRun = 0
    for ($x = 8; $x -lt $W - 8; $x += 3) {
        $r = Hit $x $ymid
        $isMaxCol = ($x -ge $W - 2 * $cw) -and ($x -lt $W - $cw)
        if ($isMaxCol) { $maxRun++ }
        if (($isMaxCol -and $r -ne 9) -or ((-not $isMaxCol) -and $r -ne 1)) { $bad += "x=$x -> $r" }
    }
    Check "scan along the bar: HTMAXBUTTON only over the maximize button, HTCLIENT elsewhere (sidebar header, toolbar group, gaps)" ($bad.Count -eq 0) ("$maxRun samples over the button; first misses: " + (($bad | Select-Object -First 4) -join "; "))
    # the title bar's left end (sidebar header), a toolbar position and a gap are plain client area
    foreach ($x in 20, 80, 200, 400, [int]($W / 2)) { Check "bar at x=$x = HTCLIENT" ((Hit $x $ymid) -eq 1) ("got " + (Hit $x $ymid)) }
    $r = Send-Control $p "ping"
    "ping: $($r.result | ConvertTo-Json -Compress)"
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
