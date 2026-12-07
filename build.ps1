#
# Сборка AIO-Temp из исходников.
# Нужен .NET Framework 4.8 (csc.exe уже есть в Windows) и папка SDK.
#
$ErrorActionPreference = 'Stop'

$root   = Split-Path -Parent $MyInvocation.MyCommand.Path
$src    = Join-Path $root 'src\AIO-Temp.cs'
$sdkBin = Join-Path $root 'SDK\VC#\SystemInfos\vs2008\bin\x64\Release'
$csc    = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'

if (-not (Test-Path $csc)) {
    throw 'Не найден csc.exe из .NET Framework 4.8. Установи .NET Framework 4.8.'
}
if (-not (Test-Path (Join-Path $sdkBin 'SystemInfos.exe'))) {
    throw "Не найдена папка SDK: $sdkBin`nСкопируй туда SystemInfos.exe и HWiNFO64.dll из комплекта LOVINGCOOL."
}
if (-not (Test-Path $src)) {
    throw "Не найден исходник: $src"
}

# Newtonsoft.Json.dll нужен и для компиляции, и во время работы — кладём рядом с .exe
$json = Join-Path $sdkBin 'Newtonsoft.Json.dll'
Copy-Item $json (Join-Path $root 'Newtonsoft.Json.dll') -Force

& $csc /nologo /target:winexe /optimize+ /codepage:65001 `
    /win32icon:"$root\app.ico" `
    /win32manifest:"$root\app.manifest" `
    /out:"$root\AIO-Temp.exe" `
    /reference:System.dll /reference:System.Core.dll `
    /reference:System.Drawing.dll /reference:System.Windows.Forms.dll `
    /reference:"$json" `
    "$src"

if ($LASTEXITCODE -ne 0) {
    throw "csc завершился с кодом $LASTEXITCODE"
}

$exe = Get-Item (Join-Path $root 'AIO-Temp.exe')
Write-Host ("Готово: {0} ({1:N0} КБ)" -f $exe.FullName, ($exe.Length / 1KB))
