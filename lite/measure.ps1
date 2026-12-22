param([ValidateRange(10,3600)][int]$Seconds = 120)
$ErrorActionPreference = 'Stop'
$processes = @(Get-Process -Name 'AIO-Temp','SystemInfos' -ErrorAction SilentlyContinue)
if (-not $processes.Count) { throw 'Start AIO-Temp first.' }
$before = foreach ($p in $processes) {
    [PSCustomObject]@{ Id=$p.Id; Name=$p.ProcessName; Started=$p.StartTime; CPU=$p.TotalProcessorTime.TotalSeconds }
}
$clock = [Diagnostics.Stopwatch]::StartNew()
Write-Host "Measuring $Seconds seconds. Leave the processes running."
Start-Sleep -Seconds $Seconds
$total = 0.0
$rows = foreach ($sample in $before) {
    $p = Get-Process -Id $sample.Id -ErrorAction SilentlyContinue
    if (!$p -or $p.StartTime -ne $sample.Started) { throw 'Process exited or restarted. Repeat measurement.' }
    $used = $p.TotalProcessorTime.TotalSeconds - $sample.CPU
    $percent = 100.0 * $used / $clock.Elapsed.TotalSeconds
    $total += $percent
    [PSCustomObject]@{ Process=$p.ProcessName; PID=$p.Id; CPU_seconds=[math]::Round($used,3);
        OneCorePct=[math]::Round($percent,3); SystemPct=[math]::Round($percent/[Environment]::ProcessorCount,4);
        WorkingSetMB=[math]::Round($p.WorkingSet64/1MB,1); Path=$p.Path }
}
$rows | Format-Table -AutoSize
Write-Host ('Sum of listed processes, % of one logical CPU: {0:N3}' -f $total)
