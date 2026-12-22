# Build the Windows installer with the driver that shipped in the 1.2.0 release.
# Use the offline installer from Portable or opt in to a verified download.
param([switch]$DownloadDriver)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $driver = Join-Path $PSScriptRoot 'installer\PawnIO_setup.exe'
    $expected = '1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032'
    if (!(Test-Path -LiteralPath $driver -PathType Leaf)) {
        if (!$DownloadDriver) { throw 'Copy PawnIO_setup.exe to installer or pass -DownloadDriver.' }
        $url = 'https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe'
        $tmp = [IO.Path]::GetTempFileName()
        try {
            Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $tmp
            if ((Get-FileHash -LiteralPath $tmp -Algorithm SHA256).Hash -ne $expected) {
                throw 'Download failed SHA-256 verification.'
            }
            Move-Item -LiteralPath $tmp -Destination $driver
        } finally {
            if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
        }
    }
    if ((Get-FileHash -LiteralPath $driver -Algorithm SHA256).Hash -ne $expected) {
        throw 'Expected the original PawnIO 2.2.0 installer.'
    }
    & .\build.ps1 -Test
    & makensis.exe -INPUTCHARSET UTF8 installer\setup.nsi
    if ($LASTEXITCODE -ne 0) { throw 'NSIS build failed' }
} finally {
    Pop-Location
}
