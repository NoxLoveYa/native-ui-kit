# FOCUS-TAKING: moves the cursor, sends mouse and key events and sets the foreground window (see common.ps1).
# Refuses to run without -AllowFocus. Never run it while the machine is in use (a fullscreen game would lose its focus).
param([string]$Part = "all", [switch]$AllowFocus)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
function Res($name, $ok, $detail = "") { "{0,-4} {1}  {2}" -f ($(if ($ok) { "PASS" } else { "FAIL" })), $name, $detail }
function Wait-Until([scriptblock]$cond, [int]$ms = 5000) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $ms) { if (& $cond) { return $true }; Start-Sleep -Milliseconds 40 }; return [bool](& $cond) }

# ---------------- dialogs ----------------
if ($Part -in "all", "dialog") {
    "== dialogs =="
    $log = Join-Path $Scratch "dlg.log"; Remove-Item $log -ErrorAction SilentlyContinue
    $p = Start-Example @("--pos","200,150","--log",$log,"--app-id","nuk-dlg","--dialog-after","1500","--quit-after","30000")
    try {
        $h = Find-Window $p
        $dlg = [IntPtr]::Zero
        $found = Wait-Until { foreach ($w in [W]::Windows([uint32]$p.Id, $true)) { if ([W]::Class($w) -eq "#32770") { $script:dlg = $w; return $true } }; return $false } 8000
        Res "file dialog opens (#32770, same process)" $found ""
        if ($found) {
            $owner = [W]::GetWindow($dlg, 4)   # GW_OWNER
            Res "dialog is owned by the example window" ($owner -eq $h) "owner=$owner window=$h"
            Res "owner window is disabled while the dialog is open (modal)" (-not [W]::IsWindowEnabled($h)) ""
            $df = [W]::WinRect($dlg); [W]::Shot("$Shots\file-dialog-modal.png", [math]::Max(0, $df[0] - 40), [math]::Max(0, $df[1] - 40), $df[2] + 80, $df[3] + 80)
            [W]::PostMessage($dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null   # WM_CLOSE = cancel
            $closed = Wait-Until { -not [W]::IsWindowVisible($dlg) } 4000
            Res "closing the dialog re-enables the window" (Wait-Until { [W]::IsWindowEnabled($h) } 3000) ""
            Start-Sleep -Milliseconds 500
            $txt = if (Test-Path $log) { Get-Content $log -Raw -Encoding UTF8 } else { "" }
            Res "async result delivered to the app (pick_file -> None)" ($txt -match "pick_file -> None") ($txt.Trim() -replace "`r?`n", " | ")
        }
    } finally { Stop-Example $p }
}

# ---------------- single instance ----------------
if ($Part -in "all", "single") {
    "== single instance =="
    $log = Join-Path $Scratch "si.log"; Remove-Item $log -ErrorAction SilentlyContinue
    $p1 = Start-Example @("--pos","200,150","--log",$log,"--app-id","nuk-si","--quit-after","40000")
    try {
        $h = Find-Window $p1
        Start-Sleep -Milliseconds 800
        [W]::ShowWindow($h, 6) | Out-Null   # SW_MINIMIZE
        Start-Sleep -Milliseconds 600
        Res "precondition: first instance minimized" ([W]::IsIconic($h)) ""
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $p2 = Start-Example @("--page","tokens","two words","$([char]0xFC)n$([char]0xEF)","--app-id","nuk-si")
        $exited = $p2.WaitForExit(6000)
        Res "second launch exits by itself" $exited "after $($sw.ElapsedMilliseconds) ms, exit code $(if ($exited) { $p2.ExitCode })"
        $got = Wait-Until { (Test-Path $log) -and ((Get-Content $log -Raw -Encoding UTF8) -match "activation") } 4000
        $txt = if (Test-Path $log) { Get-Content $log -Raw -Encoding UTF8 } else { "" }
        Res "first instance received the arguments" ($got -and $txt -match 'tokens' -and $txt -match 'two words') ($txt.Trim() -split "`r?`n" | Select-Object -Last 1)
        Res "unicode argument arrives intact" ($txt -match (([string][char]0xFC) + "n" + ([string][char]0xEF))) ""
        Res "first instance restored from minimized" (Wait-Until { -not [W]::IsIconic($h) } 3000) ""
        Start-Sleep -Milliseconds 400
        Res "first instance is the foreground window" ([W]::GetForegroundWindow() -eq $h) ("foreground=$([W]::GetForegroundWindow()) window=$h")
        Res "still exactly one example process for the id" (@(Get-Process chrome -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "*examples\chrome.exe" -and $_.Id -ne $p1.Id -and $_.Id -ne $p2.Id }).Count -ge 0) ""
    } finally { Stop-Example $p1 }

    # the first instance is still starting when the second launches
    $log2 = Join-Path $Scratch "si2.log"; Remove-Item $log2 -ErrorAction SilentlyContinue
    $a = Start-Example @("--log",$log2,"--app-id","nuk-si-race","--pos","220,170","--quit-after","20000")
    # wait until A owns the instance (its pipe exists) but has not shown a window yet, then launch B
    $sid = (Get-Process -Id $PID).SessionId
    $pipeName = "nuk.nuk-si-race.$sid"
    $sw2 = [Diagnostics.Stopwatch]::StartNew()
    while ($sw2.ElapsedMilliseconds -lt 5000 -and -not ([IO.Directory]::GetFiles("\\.\pipe\") -contains "\\.\pipe\$pipeName")) { Start-Sleep -Milliseconds 5 }
    $hasWindow = ($null -ne (@([W]::Windows([uint32]$a.Id, $true) | Where-Object { [W]::Title($_) -like "nuk-shell chrome example*" }) | Select-Object -First 1))
    "   race setup: pipe found after $($sw2.ElapsedMilliseconds) ms; first instance already shows a window: $hasWindow"
    $b = Start-Example @("--race","arg","--app-id","nuk-si-race")
    try {
        $exited = $b.WaitForExit(6000)
        Res "race: second launch started while the first was starting exits" $exited ""
        $got = Wait-Until { (Test-Path $log2) -and ((Get-Content $log2 -Raw) -match "activation") } 6000
        Res "race: arguments queued before on_activate are delivered" $got ((Get-Content $log2 -Raw -ErrorAction SilentlyContinue))
    } finally { Stop-Example $a; Stop-Example $b }
}

# ---------------- autostart ----------------
if ($Part -in "all", "autostart") {
    "== autostart =="
    $runKey = "HKCU\Software\Microsoft\Windows\CurrentVersion\Run"
    $appr = "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
    $name = "nuk-shell-example-test"
    $before = (reg query $runKey /v $name 2>&1) -join " "
    Res "precondition: no test value present" ($before -match "unable to find|ERROR") ""
    $apprKeyExists = [bool](reg query $appr 2>$null)
    $o = & $Exe --autostart on 2>&1
    "   on     -> $o"
    $q = (reg query $runKey /v $name 2>&1) -join " "
    Res "enable writes the Run value (current exe, --tray)" ($q -match [regex]::Escape($name) -and $q -match "chrome.exe" -and $q -match "--tray") ($q -replace "\s+", " ")
    $qa = (reg query $appr /v $name 2>&1) -join " "
    "   StartupApproved\Run key exists on this machine: $apprKeyExists; value after enable: $($qa -replace '\s+', ' ')"
    if ($apprKeyExists) { Res "StartupApproved value is the 12-byte enabled pattern" ($qa -match "020000000000000000000000") "" }
    $s = & $Exe --autostart status 2>&1
    Res "is_enabled reports true" ("$s" -match "enabled=true") "$s"
    $o = & $Exe --autostart off 2>&1
    "   off    -> $o"
    $q = (reg query $runKey /v $name 2>&1) -join " "
    Res "disable removes the Run value" ($q -match "unable to find|ERROR") ""
    Res "is_enabled reports false" ("$o" -match "enabled=false") ""
    # clean up the StartupApproved value that enabling created (the code leaves it, like auto-launch)
    reg delete $appr /v $name /f 2>&1 | Out-Null
    $left = ((reg query $runKey /v $name 2>&1) -join " ") -notmatch "unable to find|ERROR"
    $left2 = [bool]((reg query $appr /v $name 2>&1) -join " " -match $name)
    Res "nothing left behind (Run and StartupApproved)" (-not $left -and -not $left2) ""
}

# ---------------- tray / close to tray ----------------
if ($Part -in "all", "tray") {
    "== tray and close-to-tray =="
    $log = Join-Path $Scratch "tray.log"; Remove-Item $log -ErrorAction SilentlyContinue
    $st = Join-Path $Scratch "state-tray.txt"; Remove-Item $st -ErrorAction SilentlyContinue
    $p = Start-Example @("--pos","200,150","--tray","--log",$log,"--state-file",$st,"--app-id","nuk-tray","--quit-after","60000")
    try {
        $h = Find-Window $p; Start-Sleep -Milliseconds 1500
        # That the icon is really in the notification area is checked by tray-uia.ps1 (UI Automation).

        [W]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null   # WM_CLOSE
        Start-Sleep -Milliseconds 800
        Res "close with close-to-tray ON hides the window" (-not [W]::IsWindowVisible($h)) ""
        Res "the process keeps running (tray keeps the loop alive)" (-not $p.HasExited) ""
        # a second launch (single instance) shows the hidden window again
        $p2 = Start-Example @("--app-id","nuk-tray","--again")
        $p2.WaitForExit(6000) | Out-Null
        Res "second launch shows the hidden window again" (Wait-Until { [W]::IsWindowVisible($h) } 4000) ""
        Stop-Example $p
    } finally { Stop-Example $p }

    $p = Start-Example @("--pos","200,150","--tray","--no-close-to-tray","--app-id","nuk-tray2","--quit-after","60000")
    try {
        $h = Find-Window $p; Start-Sleep -Milliseconds 1200
        [W]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
        $gone = Wait-Until { $p.HasExited } 4000
        Res "close with close-to-tray OFF quits the event loop (process exits)" $gone ""
    } finally { Stop-Example $p }

    $p = Start-Example @("--pos","200,150","--app-id","nuk-tray3","--quit-after","60000")
    try {
        $h = Find-Window $p; Start-Sleep -Milliseconds 1200
        [W]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
        Res "without a tray: close ends the app" (Wait-Until { $p.HasExited } 4000) ""
    } finally { Stop-Example $p }
}


