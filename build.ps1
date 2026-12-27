# Build AIO-Temp for Windows x64. Keep the official PawnIO installer unchanged.
param([switch]$DownloadDriver)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    New-Item -ItemType Directory -Force -Path out | Out-Null
    $driver = Join-Path $PSScriptRoot 'out\PawnIO_setup.exe'
    $expected = '1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032'
    if (!(Test-Path -LiteralPath $driver -PathType Leaf)) {
        if (!$DownloadDriver) { throw 'Copy PawnIO_setup.exe to out or pass -DownloadDriver.' }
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
    if ((Get-FileHash 'third-party\PawnIO.Modules\IntelMSR.bin' -Algorithm SHA256).Hash -ne '30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12') {
        throw 'Unexpected IntelMSR module.'
    }
    if ((Get-FileHash 'third-party\PawnIO.Modules\AMDFamily17.bin' -Algorithm SHA256).Hash -ne 'dae74615761b78bdf064dfb3e136252ddcc6fc727d88f14738d0e5800d427a91') {
        throw 'Unexpected AMDFamily17 module.'
    }
    $target = 'x86_64-pc-windows-msvc'
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $root = $PSScriptRoot
    $zipPath = Join-Path $PSScriptRoot 'out\Source.zip'
    if (Test-Path $zipPath) {Remove-Item -LiteralPath $zipPath}
    $zip = [IO.Compression.ZipFile]::Open($zipPath, 'Create')
    try {
        foreach ($name in (Get-Content 'source-files.txt')) {
            if ($name -match '(^[./\\]*[/\\]|(^|/)\.\.(/|$)|:|\\|^(sdk|out|target|dist)/|\.(exe|dll|sys|msi|cab|zip|7z|rar|pfx|key)$)' -or
                ($name -match '\.bin$' -and $name -cnotin @('third-party/PawnIO.Modules/IntelMSR.bin','third-party/PawnIO.Modules/AMDFamily17.bin'))) {
                throw "Unexpected source entry: $name"
            }
            $file = Join-Path $root $name
            if ((Get-Item -Force -LiteralPath $file).Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw "Source links are not allowed: $name"
            }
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
    $setup = 'AIO-Temp-1.0.1-Setup.exe'
    $full = 'AIO-Temp-1.0.1-Full.zip'
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    Copy-Item out\AIO-Temp-Rust-Setup.exe "dist\$setup" -Force
    $fullPath = Join-Path $root "dist\$full"
    if (Test-Path $fullPath) {Remove-Item -LiteralPath $fullPath}
    $zip = [IO.Compression.ZipFile]::Open($fullPath, 'Create')
    try {
        $items = @("dist\$setup", 'out\Source.zip', 'README.md', 'LICENSE', 'THIRD-PARTY.txt', 'Rust-licenses.html', 'third-party\PawnIO.Modules\COPYING')
        foreach ($name in $items) {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $root $name), (Split-Path $name -Leaf))
        }
    } finally { $zip.Dispose() }
    @($setup, $full) | ForEach-Object {
        (Get-FileHash "dist\$_" -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + $_
    } | Set-Content -Encoding ASCII dist\SHA256SUMS.txt
} finally {
    Pop-Location
}
