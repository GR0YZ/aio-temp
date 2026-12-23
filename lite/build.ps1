param([switch]$Test)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$module = 'third-party\PawnIO.Modules\IntelMSR.bin'
$options = @('/nologo','/platform:x64','/optimize+','/codepage:65001',"/resource:$module,IntelMSR.bin",
    '/reference:System.dll','/reference:System.Core.dll')
$sources = @('src\IntelTemperature.cs','src\Display.cs','src\Sampling.cs')
& $csc @options /target:winexe /win32icon:app.ico /win32manifest:app.manifest /out:AIO-Temp.exe /reference:System.Drawing.dll /reference:System.Windows.Forms.dll @sources src\AIO-Temp.cs
if ($LASTEXITCODE -ne 0) { throw 'Application build failed' }
if ($Test) {
    & $csc @options /target:exe /out:tests\Tests.exe @sources tests\Tests.cs
    if ($LASTEXITCODE -ne 0) { throw 'Test build failed' }
    & .\tests\Tests.exe
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
}
