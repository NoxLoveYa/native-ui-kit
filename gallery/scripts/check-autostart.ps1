# Phase 2 done check, manual step 7 of section 12 WP4, the registry half: `autostart on` writes the HKCU Run value
# "nuk-gallery", `autostart query` reports it, `autostart off` removes it. Quiet, through the `--control stdin`
# channel (see common.ps1). The registry is only READ here (Get-ItemProperty) except for the cleanup at the end, which
# removes only values this script saw appear.
. (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "common.ps1")
$ErrorActionPreference = "Continue"
$fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = "") { if ($ok) { "PASS $name  $detail" } else { $script:fail++; "FAIL $name  $detail" } }

$runKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$apprKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
$name = "nuk-gallery"
function Get-Val([string]$key, [string]$n) { try { return (Get-ItemProperty -Path $key -Name $n -ErrorAction Stop).$n } catch { return $null } }
function Show-Val($v) { if ($v -is [byte[]]) { ($v | ForEach-Object { $_.ToString("x2") }) -join " " } else { "$v" } }

# Never touch a value the owner may have set: the check only runs when there is none.
$preRun = Get-Val $runKey $name
$preAppr = Get-Val $apprKey $name
if ($null -ne $preRun) { "SKIP: HKCU Run value '$name' already exists ($preRun); not touching it"; exit 0 }

$log = Join-Path $Scratch "autostart-check.log"
$p = Start-Gallery @("--size", "880,700") $log @{ NUK_GALLERY_QUIT_MS = 30000 }
try {
    $h = Wait-MainWindow $p
    Check "window opens" ($h -ne [IntPtr]::Zero)
    $r = Send-Control $p "autostart query"
    Check "query before: off, no Run value" ($r.ok -and $r.result.enabled -eq $false -and $null -eq (Get-Val $runKey $name)) "enabled=$($r.result.enabled)"

    $r = Send-Control $p "autostart on"
    $v = Get-Val $runKey $name
    "  HKCU Run '$name' = $v"
    "  StartupApproved '$name' = $(Show-Val (Get-Val $apprKey $name))"
    Check "on: the Run value exists and starts this executable" ($r.ok -and $r.result.enabled -eq $true -and $v -eq ('"' + $Exe + '"')) "enabled=$($r.result.enabled)"
    $r = Send-Control $p "autostart query"
    Check "query: on, not stale" ($r.ok -and $r.result.enabled -eq $true -and $r.result.stale -eq $false) "enabled=$($r.result.enabled) stale=$($r.result.stale)"

    $r = Send-Control $p "autostart off"
    $v = Get-Val $runKey $name
    "  HKCU Run '$name' after off = " + $(if ($null -eq $v) { "(no value)" } else { $v })
    Check "off: no Run value left" ($r.ok -and $r.result.enabled -eq $false -and $null -eq $v) "enabled=$($r.result.enabled)"
    $r = Send-Control $p "autostart query"
    Check "query after off: off" ($r.ok -and $r.result.enabled -eq $false)
    $left = Get-Val $apprKey $name
    "  StartupApproved '$name' after off = " + $(if ($null -eq $left) { "(no value)" } else { Show-Val $left })
} finally {
    Stop-Gallery $p
    # Cleanup of what the run created (never what was there before).
    if ($null -eq $preRun -and $null -ne (Get-Val $runKey $name)) { Remove-ItemProperty -Path $runKey -Name $name -ErrorAction SilentlyContinue; "cleanup: removed the Run value" }
    if ($null -eq $preAppr -and $null -ne (Get-Val $apprKey $name)) { Remove-ItemProperty -Path $apprKey -Name $name -ErrorAction SilentlyContinue; "cleanup: removed the StartupApproved value" }
}
"$fail check(s) failed"
