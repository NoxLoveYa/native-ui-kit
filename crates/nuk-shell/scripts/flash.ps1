# FOCUS-TAKING: moves the cursor, sends mouse and key events and sets the foreground window (see common.ps1).
# Refuses to run without -AllowFocus. Never run it while the machine is in use (a fullscreen game would lose its focus).
param([string[]]$ExtraArgs = @(), [int]$Trials = 3, [hashtable]$Env = @{}, [string]$Tag = "default", [switch]$AllowFocus)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
Add-Type -AssemblyName System.Drawing
# sample a patch inside the future window (the blank interior), as fast as possible, from before launch to 2.5 s after
$px = 500; $py = 400; $pw = 120; $ph = 60
Add-Type -AssemblyName System.Windows.Forms
# a mid-grey form behind the future window: a white or black flash then differs from both the grey and the Mica colour
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'; $form.StartPosition = 'Manual'; $form.BackColor = [System.Drawing.Color]::FromArgb(128, 128, 128)
$form.Bounds = New-Object System.Drawing.Rectangle 150, 100, 900, 560; $form.ShowInTaskbar = $false
$form.Show(); [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 400
for ($t = 1; $t -le $Trials; $t++) {
    $samples = New-Object System.Collections.Generic.List[object]
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = $null
    $launched = $false
    $stop = 2800
    $frames = @()
    while ($sw.ElapsedMilliseconds -lt ($stop + 400)) {
        if (-not $launched -and $sw.ElapsedMilliseconds -gt 300) {
            $a = @("--pos","200,150","--size","760,420","--app-id","nuk-flash-$t","--quit-after","4000") + $ExtraArgs
            $err = Join-Path $Scratch "flash-err.txt"; Remove-Item $err -ErrorAction SilentlyContinue
            $epoch0 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - $sw.ElapsedMilliseconds
            $p = Start-Example $a ($Env + @{ NUK_CHROME_TRACE = "1" }) $err
            $launched = $true; $launchT = $sw.ElapsedMilliseconds
        }
        $now = $sw.Elapsed.TotalMilliseconds
        $b = [W]::Cap($px, $py, $pw, $ph)
        $m = [W]::Mean($b, 0, 0, $pw, $ph)
        $b.Dispose()
        $samples.Add([pscustomobject]@{ t = $now; r = $m[0]; g = $m[1]; b = $m[2] })
    }
    Stop-Example $p
    $errText = $p.StandardError.ReadToEnd()
    # segments: consecutive samples whose colour differs by more than 4 start a new segment
    $segs = @(); $cur = $null
    foreach ($s in $samples) {
        if ($cur -eq $null -or ([math]::Abs($s.r - $cur.r) + [math]::Abs($s.g - $cur.g) + [math]::Abs($s.b - $cur.b)) -gt 6) {
            if ($cur) { $segs += $cur }
            $cur = [pscustomobject]@{ t0 = $s.t; t1 = $s.t; r = $s.r; g = $s.g; b = $s.b; n = 1 }
        } else { $cur.t1 = $s.t; $cur.n++ }
    }
    if ($cur) { $segs += $cur }
    "[$Tag] trial $t : $($samples.Count) samples ({0:N1} ms each), launched at {1:N0} ms" -f ($samples[-1].t / $samples.Count), $launchT
    # a flash = any sample outside the range between the baseline (grey, 128) and the final colour
    $final = $samples[-1]; $lumF = ($final.r + $final.g + $final.b) / 3
    $lo = [math]::Min(128, $lumF) - 12; $hi = [math]::Max(128, $lumF) + 12
    $bad = @($samples | Where-Object { $l = ($_.r + $_.g + $_.b) / 3; $l -lt $lo -or $l -gt $hi })
    $transition = @($samples | Where-Object { $l = ($_.r + $_.g + $_.b) / 3; [math]::Abs($l - 128) -gt 6 -and [math]::Abs($l - $lumF) -gt 6 })
    "   flash check: final lum {0:N0}, allowed range [{1:N0},{2:N0}], samples outside: {3}, samples in the fade: {4} ({5:N0} ms)" -f $lumF, $lo, $hi, $bad.Count, $transition.Count, ($transition.Count * 3.7)
    # keep only the long segments and the transition; skip the long fade list
    foreach ($s in $segs) { if ($s.n -ge 20 -or $s -eq $segs[0]) { "   {0,7:N0}-{1,7:N0} ms  n={2,3}  rgb=({3:N0},{4:N0},{5:N0})" -f $s.t0, $s.t1, $s.n, $s.r, $s.g, $s.b } }
    if ($errText) { ($errText -split "`r?`n") | Where-Object { $_ -match "nuk-shell chrome" } | ForEach-Object { if ($_ -match "at (\d+) ms") { "   trace: {0}  => sampler t = {1:N0} ms" -f $_.Trim(), ([int64]$Matches[1] - $epoch0) } } }
    Start-Sleep -Milliseconds 500
}
$form.Close()
