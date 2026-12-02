<#
.SYNOPSIS
  Samples CPU, memory and GPU counters of a process once a second (DESIGN.md 6.0) and writes a CSV.

.DESCRIPTION
  Counters (English counter names):
    \Process(<name>*)\% Processor Time            -> cpu_cores = value / 100 (summed over instances)
    \Process(<name>*)\Working Set                 -> working_set_mb
    \Process(<name>*)\Private Bytes               -> private_mb
    \GPU Engine(pid_<pid>_*engtype_3D)\Utilization Percentage  -> gpu3d_pct (sum)
    \GPU Process Memory(pid_<pid>_*)\Dedicated Usage           -> gpu_dedicated_mb (sum)
  The first Get-Counter sample of a rate counter is meaningless, so it is dropped. Start the sampler when the process is
  already rendering: the GPU Engine instances are expanded when sampling starts.
  A summary (mean/median/max over the samples after -WarmupSeconds) is printed and written to <Out>.summary.txt.

.EXAMPLE
  .\run-sampler.ps1 -ProcessNames slint-preview -Seconds 120 -WarmupSeconds 10 -Out ..\..\results\slint-skia-sampler.csv
#>
param(
    [Parameter(Mandatory)] [string[]] $ProcessNames,
    [int] $Seconds = 120,
    [int] $WarmupSeconds = 10,
    [string] $Out = "sampler.csv",
    [int] $IntervalSeconds = 1
)
$ErrorActionPreference = "Stop"

$pids = @()
foreach ($n in $ProcessNames) {
    $found = @(Get-Process -Name ($n -replace '\.exe$', '') -ErrorAction SilentlyContinue)
    if ($found.Count -eq 0) { throw "process '$n' is not running" }
    $pids += $found.Id
}
$pids = $pids | Sort-Object -Unique
Write-Host "sampling pids: $($pids -join ', ')"

$paths = @()
foreach ($n in $ProcessNames) {
    $n = $n -replace '\.exe$', ''
    $paths += "\Process($n*)\% Processor Time"
    $paths += "\Process($n*)\Working Set"
    $paths += "\Process($n*)\Private Bytes"
}
foreach ($p in $pids) {
    $paths += "\GPU Engine(pid_${p}_*engtype_3D)\Utilization Percentage"
    $paths += "\GPU Process Memory(pid_${p}_*)\Dedicated Usage"
}

$dir = Split-Path -Parent ([System.IO.Path]::GetFullPath($Out))
if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
"elapsed_s,cpu_cores,working_set_mb,private_mb,gpu3d_pct,gpu_dedicated_mb" | Set-Content -Encoding ascii $Out

$rows = New-Object System.Collections.Generic.List[object]
$t0 = $null
$first = $true
Get-Counter -Counter $paths -SampleInterval $IntervalSeconds -MaxSamples ($Seconds + 1) -ErrorAction SilentlyContinue | ForEach-Object {
    if ($first) { $first = $false; $t0 = $_.Timestamp; return }
    $cpu = 0.0; $ws = 0.0; $pb = 0.0; $gpu = 0.0; $gmem = 0.0
    foreach ($s in $_.CounterSamples) {
        $path = $s.Path.ToLowerInvariant()
        if     ($path -like '*\% processor time') { $cpu += $s.CookedValue / 100.0 }
        elseif ($path -like '*\working set')      { $ws += $s.CookedValue / 1MB }
        elseif ($path -like '*\private bytes')    { $pb += $s.CookedValue / 1MB }
        elseif ($path -like '*utilization percentage') { $gpu += $s.CookedValue }
        elseif ($path -like '*dedicated usage')   { $gmem += $s.CookedValue / 1MB }
    }
    $el = ($_.Timestamp - $t0).TotalSeconds
    $row = [pscustomobject]@{ elapsed_s = [math]::Round($el, 1); cpu_cores = [math]::Round($cpu, 4); working_set_mb = [math]::Round($ws, 1); private_mb = [math]::Round($pb, 1); gpu3d_pct = [math]::Round($gpu, 2); gpu_dedicated_mb = [math]::Round($gmem, 1) }
    $rows.Add($row)
    $line = '{0},{1},{2},{3},{4},{5}' -f $row.elapsed_s, $row.cpu_cores, $row.working_set_mb, $row.private_mb, $row.gpu3d_pct, $row.gpu_dedicated_mb
    # another process (indexer, antivirus) can hold the file for a moment: retry instead of aborting the run (seen once in the mem phase)
    for ($try = 0; $try -lt 20; $try++) {
        try { Add-Content -Encoding ascii $Out $line -ErrorAction Stop; break } catch { Start-Sleep -Milliseconds 50 }
    }
}

$use = @($rows | Where-Object { $_.elapsed_s -ge $WarmupSeconds })
if ($use.Count -eq 0) { $use = @($rows) }
function Stat($name, $vals) {
    $v = @($vals | Sort-Object)
    if ($v.Count -eq 0) { return "{0,-18} no samples" -f $name }
    $mean = ($v | Measure-Object -Average).Average
    $med = $v[[int][math]::Floor(($v.Count - 1) / 2)]
    "{0,-18} mean {1,9:N3}  median {2,9:N3}  max {3,9:N3}" -f $name, $mean, $med, $v[-1]
}
$summary = @(
    "samples: $($rows.Count) total, $($use.Count) after ${WarmupSeconds}s warm-up; pids $($pids -join ',')"
    (Stat "cpu_cores" ($use | ForEach-Object cpu_cores))
    (Stat "working_set_mb" ($use | ForEach-Object working_set_mb))
    (Stat "private_mb" ($use | ForEach-Object private_mb))
    (Stat "gpu3d_pct" ($use | ForEach-Object gpu3d_pct))
    (Stat "gpu_dedicated_mb" ($use | ForEach-Object gpu_dedicated_mb))
    "memory growth first->last sample (private_mb): " + [math]::Round(($use[-1].private_mb - $use[0].private_mb), 1) + " MB"
)
$summary | ForEach-Object { Write-Host $_ }
$summary | Set-Content -Encoding ascii "$Out.summary.txt"
Write-Host "wrote $Out"
