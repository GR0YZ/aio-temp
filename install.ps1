#
# Установка AIO-Temp: задача планировщика (запуск при входе, с правами администратора) + запуск.
#
$ErrorActionPreference = 'Stop'

$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe = Join-Path $dir 'AIO-Temp.exe'
if (-not (Test-Path $exe)) {
    throw "Рядом со скриптом не найден AIO-Temp.exe: $exe"
}

# --- повышение прав ---------------------------------------------------------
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

# --- снимаем блокировку скачанных файлов ------------------------------------
Get-ChildItem -Path $dir -Recurse -File -Include '*.exe', '*.dll' -ErrorAction SilentlyContinue |
    Unblock-File -ErrorAction SilentlyContinue

# --- останавливаем уже запущенный экземпляр ---------------------------------
Get-Process -Name 'AIO-Temp' -ErrorAction SilentlyContinue | Stop-Process -Force
Get-Process -Name 'SystemInfos' -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 800

# --- задача планировщика ----------------------------------------------------
$user      = "$env:USERDOMAIN\$env:USERNAME"
$action    = New-ScheduledTaskAction -Execute $exe -WorkingDirectory $dir
$trigger   = New-ScheduledTaskTrigger -AtLogOn -User $user
$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
$settings  = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
                                           -StartWhenAvailable -MultipleInstances IgnoreNew
$settings.ExecutionTimeLimit = 'PT0S'   # без ограничения времени работы

Register-ScheduledTask -TaskName 'AIO-Temp' -Action $action -Trigger $trigger `
    -Principal $principal -Settings $settings -Force | Out-Null

Write-Host 'Задача планировщика "AIO-Temp" создана.'

Start-ScheduledTask -TaskName 'AIO-Temp'
Start-Sleep -Seconds 3

$proc = Get-Process -Name 'AIO-Temp' -ErrorAction SilentlyContinue
if ($proc) {
    Write-Host ("AIO-Temp запущен (PID {0}). Смотри иконку в трее." -f $proc.Id)
} else {
    Write-Warning 'Процесс не запустился. Проверь aio-temp.log рядом с .exe.'
}

Write-Host ''
Write-Host 'Готово. Удалить: powershell -ExecutionPolicy Bypass -File .\uninstall.ps1'
