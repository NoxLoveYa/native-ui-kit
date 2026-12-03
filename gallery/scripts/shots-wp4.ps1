# Phase 3 WP4: pictures of the pages toast, card and banner, in both themes, through the control channel, and the
# live demo commands (the toast queue with its timer, hold and undo; the card fold; the banner buttons).
# Quiet, `--compare --size 880,700`: every `shot` writes the dark main window and the light compare window
#   docs/design/phase-3-shots/<page>-<state>.png and <page>-<state>-compare.png
# Run with  powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-wp4.ps1
# Pass = every command answers ok, every picture is larger than 10 KB, the demo events arrive, and run-watched.ps1
# exits 0 (no foreground, window or cursor-clip change). Build first:
#   cargo build -p nuk-gallery --features test-control
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

# page, state, wait after the state change (ms): longer than motion.normal (150) plus the toast's one-tick start
$steps = @(
    @("toast", "default", 500), @("toast", "toast", 700), @("toast", "toast-undo", 700), @("toast", "toast-long", 700),
    @("card", "default", 500), @("card", "skins", 700),
    @("banner", "default", 500)
)

function Events($p) { @((Send-Control $p "events").result.events) }
function Has($events, [string]$page, [string]$name, [string]$value) {
    @($events | Where-Object { $_.page -eq $page -and $_.name -eq $name -and $_.value -eq $value }).Count -ge 1
}

$log = Join-Path $Scratch "shots-wp4.log"
$p = Start-Gallery @("--compare", "--page", "toast", "--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 180000 }
try {
    $h = Wait-MainWindow $p
    Check "main window opens" ($h -ne [IntPtr]::Zero)
    $two = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 8000 -and -not $two) {
        $r = Send-Control $p "ping"
        if (@($r.result.windows).Count -eq 2) { $two = $r.result } else { Start-Sleep -Milliseconds 100 }
    }
    Check "two windows (dark main, light compare)" ($null -ne $two) "scale=$($two.scale)"
    Start-Sleep -Milliseconds 800

    foreach ($s in $steps) {
        $page, $state, $wait = $s
        $null = Send-Control $p "events clear"
        $r = Send-Control $p "demo $page $state"
        Check "demo $page $state" ($r -and $r.ok -and $r.result.state -eq $state)
        Start-Sleep -Milliseconds $wait
        $name = "$page-$state.png"
        $r = Send-Control $p "shot $(Join-Path $Shots3 $name)"
        Check "shot $name" ($r -and $r.ok -and @($r.result.files).Count -eq 2) (($r.result.files | ForEach-Object { "$($_.width)x$($_.height)" }) -join " ")
        foreach ($f in @($r.result.files)) {
            $len = if (Test-Path $f.path) { (Get-Item $f.path).Length } else { 0 }
            Check "picture $(Split-Path -Leaf $f.path) > 10 KB" ($len -gt 10240) "$len bytes"
        }
        if ($page -eq "toast" -and $state -ne "default") {
            $v = (Send-Control $p "demo-cmd toast view").result
            Check "toast $state is open in the queue" ($v.open -eq $true) "text=$($v.text.Substring(0, [Math]::Min(30, $v.text.Length)))"
            Check "toast $state can_undo is $($state -eq 'toast-undo')" ($v.can_undo -eq ($state -eq "toast-undo"))
            Check "toast $state reported shown" (Has (Events $p) "toast" "shown" $state)
        }
    }

    # Toast: undo through the queue, then the timer and the hold (4000 ms + 40 ms per character: "hold" is 4160 ms)
    $null = Send-Control $p "demo toast toast-undo"
    Start-Sleep -Milliseconds 300
    $null = Send-Control $p "events clear"
    $r = Send-Control $p "demo-cmd toast undo"
    Check "toast undo runs the undo" ($r.ok -and $r.result.ran -eq $true -and $r.result.toast.open -eq $false)
    Check "toast reported undone" (Has (Events $p) "toast" "undone" "Removed Denoise from the chain")
    $r = Send-Control $p "demo-cmd toast undo"
    Check "toast undo runs only once" ($r.ok -and $r.result.ran -eq $false)

    $null = Send-Control $p "demo-cmd toast show hold"
    $null = Send-Control $p "demo-cmd toast hold on"
    Start-Sleep -Milliseconds 4700
    $v = (Send-Control $p "demo-cmd toast view").result
    Check "toast held: still open after 4.7 s (timer 4.16 s)" ($v.open -eq $true)
    $null = Send-Control $p "demo-cmd toast hold off"
    Start-Sleep -Milliseconds 3500
    $v = (Send-Control $p "demo-cmd toast view").result
    Check "toast released: starts over, still open 3.5 s later" ($v.open -eq $true)
    Start-Sleep -Milliseconds 1200
    $v = (Send-Control $p "demo-cmd toast view").result
    Check "toast released: closed after the full 4.16 s" ($v.open -eq $false)

    $null = Send-Control $p "demo-cmd toast show-undo Removed Denoise"
    $null = Send-Control $p "demo-cmd toast dismiss"
    $v = (Send-Control $p "demo-cmd toast view").result
    Check "toast dismiss keeps the undo" ($v.open -eq $false -and $v.can_undo -eq $true)
    $null = Send-Control $p "demo-cmd toast show Saved"
    $v = (Send-Control $p "demo-cmd toast view").result
    Check "the next toast clears the undo" ($v.can_undo -eq $false)
    $null = Send-Control $p "demo-cmd toast dismiss"

    # Card: the fold, through the card's own toggle()
    $null = Send-Control $p "demo card default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    $null = Send-Control $p "demo-cmd card toggle denoise"
    $null = Send-Control $p "demo-cmd card toggle denoise"
    $null = Send-Control $p "demo-cmd card toggle locked"
    $null = Send-Control $p "demo-cmd card collapse-all"
    Start-Sleep -Milliseconds 300
    $ev = Events $p
    Check "card toggled: folded then open" ((Has $ev "card" "toggled" "denoise:folded") -and (Has $ev "card" "toggled" "denoise:open"))
    Check "a locked card does not toggle" (-not (@($ev | Where-Object { $_.value -like "locked:*" }).Count))
    Check "card collapse-all reported" (Has $ev "card" "collapse-all" "")
    $r = Send-Control $p "shot $(Join-Path $Shots3 "card-collapsed.png")"
    Check "shot card-collapsed.png" ($r -and $r.ok -and @($r.result.files).Count -eq 2)
    $null = Send-Control $p "demo-cmd card expand-all"

    # Banner: the buttons, through the banner's own trigger-action() and dismiss()
    $null = Send-Control $p "demo banner default"
    Start-Sleep -Milliseconds 400
    $null = Send-Control $p "events clear"
    foreach ($c in @("action info", "action warn", "action error", "dismiss info", "dismiss error")) { $null = Send-Control $p "demo-cmd banner $c" }
    Start-Sleep -Milliseconds 300
    $ev = Events $p
    Check "banner actions reported" ((Has $ev "banner" "action" "info") -and (Has $ev "banner" "action" "warn") -and (Has $ev "banner" "action" "error"))
    Check "banner dismissals reported" ((Has $ev "banner" "dismissed" "info") -and (Has $ev "banner" "dismissed" "error"))
    $r = Send-Control $p "shot $(Join-Path $Shots3 "banner-dismissed.png")"
    Check "shot banner-dismissed.png" ($r -and $r.ok -and @($r.result.files).Count -eq 2)
    $null = Send-Control $p "demo-cmd banner reset"
} finally {
    Stop-Gallery $p
}
"$fail check(s) failed"
if ($fail -gt 0) { throw "$fail check(s) failed" }
