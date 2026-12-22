param([ValidateSet("Enable","Remove")][string]$Mode)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$exe = Join-Path $root 'AIO-Temp.exe'
$marker = Join-Path $root 'previous-task.txt'
$name = 'AIO-Temp Lite'
function Find-AioTask($taskName) {
    Get-ScheduledTask -ErrorAction Stop | Where-Object { $_.TaskPath -eq '\' -and $_.TaskName -eq $taskName }
}
function Get-AioAction($task) {
    if ($task -and $task.Actions.Count -eq 1) {
        return ([string]$task.Actions[0].Execute).Trim('"')
    }
    return ''
}
$old = Find-AioTask 'AIO-Temp'
$oldPath = Get-AioAction $old
$existing = Find-AioTask $name
if ($existing -and (Get-AioAction $existing) -ne $exe) { throw 'Another task owns this name.' }
if ($Mode -eq 'Remove') {
    if ($existing) {
        Unregister-ScheduledTask -TaskName $name -TaskPath '\' -Confirm:$false
    }
    if (Test-Path -LiteralPath $marker) {
        $path = Get-Content -LiteralPath $marker -Encoding UTF8 -TotalCount 1
        if ($oldPath -and $path -eq $oldPath -and (Test-Path -LiteralPath $oldPath)) {
            Enable-ScheduledTask -InputObject $old | Out-Null
        }
        Remove-Item -LiteralPath $marker
    }
    exit 0
}
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Application missing' }
$user = [Security.Principal.WindowsIdentity]::GetCurrent().Name
$action = New-ScheduledTaskAction -Execute $exe -WorkingDirectory $root
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $user
$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -MultipleInstances IgnoreNew
$settings.ExecutionTimeLimit = 'PT0S'
Register-ScheduledTask -TaskName $name -TaskPath '\' -Action $action -Trigger $trigger -Settings $settings -Principal $principal -Force | Out-Null
if ($old -and $old.State -ne 'Disabled' -and [IO.Path]::GetFileName($oldPath) -eq 'AIO-Temp.exe') {
    try {
        Set-Content -LiteralPath $marker -Value $oldPath -Encoding UTF8
        Disable-ScheduledTask -InputObject $old | Out-Null
    } catch {
        Unregister-ScheduledTask -TaskName $name -TaskPath '\' -Confirm:$false
        throw
    }
}
