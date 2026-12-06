$ErrorActionPreference = 'SilentlyContinue'

$app = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $app 'AIO-Temp.exe'
if (-not (Test-Path -LiteralPath $exe)) { exit 1 }

$user = "$env:USERDOMAIN\$env:USERNAME"
$action = New-ScheduledTaskAction -Execute $exe -WorkingDirectory $app
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $user
$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -MultipleInstances IgnoreNew
$settings.ExecutionTimeLimit = 'PT0S'

Register-ScheduledTask -TaskName 'AIO-Temp' -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
exit 0
