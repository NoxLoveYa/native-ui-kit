# FOCUS-TAKING: moves the cursor, sends mouse and key events and sets the foreground window (see common.ps1).
# Refuses to run without -AllowFocus. Never run it while the machine is in use (a fullscreen game would lose its focus).
param([switch]$AllowFocus)
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$p = Start-Example @("--pos","200,150","--tray","--app-id","nuk-tray-uia","--quit-after","30000")
try {
    $h = Find-Window $p; Start-Sleep -Milliseconds 2000
    $root = [System.Windows.Automation.AutomationElement]::RootElement
    $ctBtn = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Button)
    $hits = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $ctBtn)
    $found = @()
    foreach ($e in $hits) { $n = $e.Current.Name; if ($n -match "nuk") { $found += ("name='{0}' class={1} pid={2}" -f $n, $e.Current.ClassName, $e.Current.ProcessId) } }
    "buttons in the whole UIA tree: $($hits.Count); matching 'nuk': $($found.Count)"
    $found
    # the overflow chevron: open it and look again
    $tb = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, (New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ClassNameProperty), "Shell_TrayWnd"))
    if ($tb) {
        $chev = $tb.FindAll([System.Windows.Automation.TreeScope]::Descendants, $ctBtn) | Where-Object { $_.Current.Name -match "chevron|Show hidden icons" }
        "chevron buttons: $(@($chev).Count) $(@($chev) | % { $_.Current.Name })"
        if (@($chev).Count -gt 0) {
            $inv = $chev[0].GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
            $inv.Invoke(); Start-Sleep -Milliseconds 800
            $hits2 = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $ctBtn)
            $f2 = @(); foreach ($e in $hits2) { if ($e.Current.Name -match "nuk") { $f2 += ("name='{0}' class={1} pid={2}" -f $e.Current.Name, $e.Current.ClassName, $e.Current.ProcessId) } }
            "after opening the overflow: buttons $($hits2.Count), matching 'nuk': $($f2.Count)"; $f2
            [W]::Key(0x1B, $true); [W]::Key(0x1B, $false)
        }
    }
} finally { Stop-Example $p }
