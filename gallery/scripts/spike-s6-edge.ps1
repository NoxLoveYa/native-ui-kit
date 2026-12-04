# HIG redesign WP1, spike S6: the scroll-edge fade (phase-hig-redesign.md 6.6). The Form page scrolls in a ScrollArea with the scroll edge; the
# demo state `scrolled` scrolls it by 120 px. This script shoots the page unscrolled and scrolled, in both themes, and reads a vertical
# line of pixels under the bar:
#   - unscrolled: no band (SE: shown only while scrolled);
#   - scrolled: the first row of the page is the page colour (`glass.page`: the page over the typical Mica colour) and the colour
#     falls off to the content over `glass.scroll-edge` (24 px).
# A quiet window is inactive, so Mica falls back to its solid typical colour and the band starts from exactly what is drawn around it
# (difference 0). An active window over a tinted wallpaper shows the Mica fill of that wallpaper instead: the difference at the top of
# the band is bounded by the spread of the reference colours (phase-4-themes-editor.md 4.1), computed at the end of this script. The
# wallpaper itself is not changed here (the owner's desktop is not ours): two real wallpapers are an owner check.
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script spike-s6-edge.ps1
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

$log = Join-Path $Scratch "spike-s6-edge.log"
$p = Start-Gallery @("--page", "form", "--size", "880,420") $log @{ NUK_GALLERY_QUIT_MS = 120000 }
function Profile([double]$x0, [double]$y0, [double]$x1, [double]$y1, [int]$n) {
    $r = Send-Control $p ("profile {0} {1} {2} {3} {4}" -f [int][math]::Round($x0), [int][math]::Round($y0), [int][math]::Round($x1), [int][math]::Round($y1), $n)
    if (-not $r -or -not $r.ok) { throw "profile: $($r.error)" }
    return $r.result.samples
}
# expected page colour: bg over the typical Mica colour (dark #202020, light #f3f3f3), per channel, 8-bit
function Over([double[]]$top, [double]$alpha, [double]$under) { return [math]::Round($top[0] * $alpha + $under * (1 - $alpha)) }
$expected = @{ "liquid-dark" = @(0x14, 0x15, 0x17); "liquid-light" = @(0xf4, 0xf5, 0xf7) }
try {
    $h = Wait-MainWindow $p
    Check "main window opens" ($h -ne [IntPtr]::Zero)
    $scale = (Send-Control $p "ping").result.scale
    $x = (168 + 330) * $scale          # inside the page column, left of the form's text
    $y0 = 48 * $scale                  # the page starts under the 48 px bar
    foreach ($theme in "liquid-dark", "liquid-light") {
        $null = Send-Control $p "theme $theme"; Start-Sleep -Milliseconds 400
        foreach ($state in "default", "scrolled") {
            $null = Send-Control $p "demo form $state"; Start-Sleep -Milliseconds 700
            $null = Send-Control $p ("shot " + (Join-Path $ShotsHig "s6-form-$state-$theme.png"))
            $s = Profile $x ($y0 + 1) $x ($y0 + 40 * $scale) 40
            "---- $theme ${state}: first rows " + (($s[0..5] | ForEach-Object { "(" + [int]$_[0] + "," + [int]$_[1] + "," + [int]$_[2] + ")" }) -join " ")
            $first = $s[0]
            $e = $expected[$theme]
            $drift = ($s[0..23] | ForEach-Object { [math]::Abs($_[0] - $first[0]) } | Measure-Object -Maximum).Maximum
            if ($state -eq "default") {
                Check "S6 $theme unscrolled: no band (the first 24 rows are one colour)" ($drift -le 2) ("drift " + [math]::Round($drift,1) + " LSB")
            } else {
                $diff = 0..2 | ForEach-Object { [math]::Abs($first[$_] - $e[$_]) } | Measure-Object -Maximum
                Check "S6 $theme scrolled: the band starts at the page colour (first row within 3 LSB of $($e -join ','))" ($diff.Maximum -le 3) ("first row ($([int]$first[0]),$([int]$first[1]),$([int]$first[2])), max diff $([math]::Round($diff.Maximum,1))")
            }
        }
    }
} finally {
    Stop-Gallery $p
}
# The difference an active Mica window shows at the top of the band: bg over the lightest and darkest reference, against the typical one.
"---- computed (phase-4-themes-editor.md 4.1 references) ----"
$cases = @(@("dark", 0x09, (0x80 / 255.0), @(0x20, 0x1c, 0x2c)), @("light", 0xf6, (0x66 / 255.0), @(0xf3, 0xe5, 0xfb)))
foreach ($c in $cases) {
    $name, $bg, $a, $refs = $c
    $typ = [int][math]::Round($bg * $a + $refs[0] * (1 - $a))
    $dark = [int][math]::Round($bg * $a + $refs[1] * (1 - $a)); $light = [int][math]::Round($bg * $a + $refs[2] * (1 - $a))
    "{0}: page colour {1:x2} over typical Mica; over the darkest reference {2:x2} ({3}), over the lightest {4:x2} ({5}) LSB difference at the top of the fade" -f $name, $typ, $dark, ($dark - $typ), $light, ($light - $typ)
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
