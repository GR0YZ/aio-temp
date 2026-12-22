param([switch]$Test)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$module = 'third-party\PawnIO.Modules\IntelMSR.bin'
$common = @('/nologo','/platform:x64','/optimize+','/codepage:65001',"/resource:$module,IntelMSR.bin",
    '/reference:System.dll','/reference:System.Core.dll',
    'src\IntelTemperature.cs','src\Display.cs','src\Sampling.cs')
& $csc @common /target:winexe /win32icon:app.ico /win32manifest:app.manifest /out:AIO-Temp.exe /reference:System.Drawing.dll /reference:System.Windows.Forms.dll src\AIO-Temp.cs
if ($LASTEXITCODE -ne 0) { throw 'Application build failed' }
if ($Test) {
    & $csc @common /target:exe /out:tests\Tests.exe tests\Tests.cs
    if ($LASTEXITCODE -ne 0) { throw 'Test build failed' }
    & .\tests\Tests.exe
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
}
