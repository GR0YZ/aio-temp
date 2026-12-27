# Build the Windows installer with the driver that shipped in the 1.2.0 release.
# Use the offline installer from Portable or opt in to a verified download.
param([switch]$DownloadDriver)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $driver = Join-Path $PSScriptRoot '..\lite\installer\PawnIO_setup.exe'
    $expected = '1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032'
    if (!(Test-Path -LiteralPath $driver -PathType Leaf)) {
        if (!$DownloadDriver) { throw 'Copy PawnIO_setup.exe to lite\installer or pass -DownloadDriver.' }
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
    if ((Get-FileHash '..\lite\third-party\PawnIO.Modules\IntelMSR.bin' -Algorithm SHA256).Hash -ne '30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12') {
        throw 'Unexpected IntelMSR module.'
    }
    $target = 'x86_64-pc-windows-msvc'
    New-Item -ItemType Directory -Force -Path out | Out-Null
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $root = (Resolve-Path '..').Path
    $zipPath = Join-Path $PSScriptRoot 'out\Source.zip'
    if (Test-Path $zipPath) {Remove-Item -LiteralPath $zipPath}
    $zip = [IO.Compression.ZipFile]::Open($zipPath, 'Create')
    try {
        foreach ($name in (Get-Content 'source-files.txt')) {
            $file = Join-Path $root $name
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file, $name)
        }
    } finally { $zip.Dispose() }
    foreach ($bin in @('AIO-Temp','AIO-Temp-Rust-Setup')) {
        & cargo build --locked --target $target --target-dir target --release --bin $bin
        if ($LASTEXITCODE) {throw "Build failed for $bin"}
        Copy-Item "target\$target\release\$bin.exe" out -Force
    }
    & cargo test --locked --target $target --target-dir target --lib --bin AIO-Temp --bin AIO-Temp-Rust-Setup
    if ($LASTEXITCODE) {throw 'Tests failed. Close AIO-Temp before running tests.'}
} finally {
    Pop-Location
}
