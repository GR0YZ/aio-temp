#
# Удаление AIO-Temp: остановка процессов + удаление задачи планировщика.
#
$ErrorActionPreference = 'SilentlyContinue'

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$isAdmin  = (New-Object Security.Principal.WindowsPrincipal $identity).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Host 'Нужны права администратора — перезапускаю с повышением (UAC)...'
    Start-Process powershell.exe -Verb RunAs -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"' + $PSCommandPath + '"')
    )
    return
}

Get-Process -Name 'AIO-Temp' -ErrorAction SilentlyContinue | Stop-Process -Force
Get-Process -Name 'SystemInfos' -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 800

if (Get-ScheduledTask -TaskName 'AIO-Temp' -ErrorAction SilentlyContinue) {
    Unregister-ScheduledTask -TaskName 'AIO-Temp' -Confirm:$false
    Write-Host 'Задача планировщика "AIO-Temp" удалена.'
} else {
    Write-Host 'Задачи "AIO-Temp" не было.'
}

Remove-Item (Join-Path $env:TEMP 'AIO-Temp.bin') -Force -ErrorAction SilentlyContinue

Write-Host 'Готово. Папку с программой можно удалить вручную.'
