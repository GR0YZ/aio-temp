$ErrorActionPreference = 'SilentlyContinue'

Get-Process -Name 'AIO-Temp' -ErrorAction SilentlyContinue | Stop-Process -Force
Get-Process -Name 'SystemInfos' -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500

Unregister-ScheduledTask -TaskName 'AIO-Temp' -Confirm:$false -ErrorAction SilentlyContinue
Remove-Item (Join-Path $env:TEMP 'AIO-Temp.bin') -Force -ErrorAction SilentlyContinue
exit 0
