# Phase 2 done check, manual step 4 of section 12 WP4: `--compare --page glass` shows both themes side by side.
# Quiet, through the `--control stdin` channel (see common.ps1). Pictures (the gallery paints its own windows):
#   docs/design/phase-2-shots/gallery-compare-glass.png            the main window (Liquid Dark)
#   docs/design/phase-2-shots/gallery-compare-glass-compare.png    the compare window (Liquid Light)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

$log = Join-Path $Scratch "compare-check.log"
$p = Start-Gallery @("--compare", "--page", "glass", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 60000 }
try {
    $h = Wait-MainWindow $p
    Check "main window opens" ($h -ne [IntPtr]::Zero)
    # The compare window is created a moment later.
    $two = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 8000 -and -not $two) {
        $r = Send-Control $p "ping"
        if (@($r.result.windows).Count -eq 2) { $two = $r.result }
        else { Start-Sleep -Milliseconds 100 }
    }
    Check "two windows" ($null -ne $two) ("compare_open=$($two.compare_open) page=$($two.page)")
    Start-Sleep -Milliseconds 1500
    $r = Send-Control $p "ping"
    $wins = @($r.result.windows | ForEach-Object { [IntPtr][int64]$_.hwnd })
    foreach ($w in $wins) {
        $rc = [G]::Rect($w)
        Check "window $w is inactive and never foreground" ([G]::HasNoActivate($w) -and -not [G]::IsForeground($w)) ("rect x={0} y={1} w={2} h={3}, dark attr={4}" -f $rc[0], $rc[1], $rc[2], $rc[3], [G]::DwmInt($w, 20))
    }
    $dark = ($wins | ForEach-Object { [G]::DwmInt($_, 20) }) | Sort-Object
    Check "one dark and one light window" ($dark.Count -eq 2 -and $dark[0] -eq 0 -and $dark[1] -eq 1) ("dwm attributes " + ($dark -join ","))
    Check "the page is glass" ($r.result.page -eq "glass")

    $r = Send-Control $p "shot $(Join-Path $Shots 'gallery-compare-glass.png')"
    Check "shot of both windows" ($r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.path) $($_.width)x$($_.height)" }) -join "; ")
    foreach ($f in $r.result.files) { Check "file exists: $(Split-Path -Leaf $f.path)" ((Test-Path $f.path) -and (Get-Item $f.path).Length -gt 10000) "$((Get-Item $f.path).Length) bytes" }

    # compare off / on over the channel
    $r = Send-Control $p "compare off"; Check "compare off closes the second window" ($r.ok -and $r.result.compare_open -eq $false)
    $r = Send-Control $p "compare on";  Check "compare on opens it again" ($r.ok -and $r.result.compare_open -eq $true)
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
