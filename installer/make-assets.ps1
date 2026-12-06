$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$dir = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) 'assets'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$iconPath = Join-Path (Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)) 'app.ico'
if (-not (Test-Path -LiteralPath $iconPath)) {
    $iconPath = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) '..\release-src\app.ico'
}

function New-Banner {
    param([int]$W, [int]$H, [string]$Out, [switch]$Small)

    $bmp = New-Object System.Drawing.Bitmap($W, $H, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic

    $rect = [System.Drawing.Rectangle]::new(0, 0, $W, $H)
    $c1 = [System.Drawing.Color]::FromArgb(27, 27, 32)
    $c2 = [System.Drawing.Color]::FromArgb(13, 13, 16)
    $brush = [System.Drawing.Drawing2D.LinearGradientBrush]::new($rect, $c1, $c2, [System.Drawing.Drawing2D.LinearGradientMode]::Vertical)
    $g.FillRectangle($brush, $rect)
    $brush.Dispose()

    $accent = [System.Drawing.Color]::FromArgb(46, 158, 99)

    if ($Small) {
        $ico = New-Object System.Drawing.Icon($iconPath, 32, 32)
        $ib = $ico.ToBitmap()
        $g.DrawImage($ib, [int](($W - 32) / 2), [int](($H - 32) / 2), 32, 32)
        $ib.Dispose(); $ico.Dispose()
    }
    else {
        $pen = [System.Drawing.Pen]::new($accent, 2)
        $g.DrawLine($pen, ($W - 1), 0, ($W - 1), $H)
        $pen.Dispose()

        $ico = New-Object System.Drawing.Icon($iconPath, 64, 64)
        $ib = $ico.ToBitmap()
        $g.DrawImage($ib, [int](($W - 64) / 2), 40, 64, 64)
        $ib.Dispose(); $ico.Dispose()

        $fTitle = [System.Drawing.Font]::new('Segoe UI', 15, [System.Drawing.FontStyle]::Bold)
        $fSub = [System.Drawing.Font]::new('Segoe UI', 7.5)
        $fTiny = [System.Drawing.Font]::new('Segoe UI', 6.5)
        $white = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::White)
        $gray = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(150, 150, 155))
        $green = [System.Drawing.SolidBrush]::new($accent)

        function Center-Text([string]$text, $font, $brushObj, [float]$y) {
            $sz = $g.MeasureString($text, $font)
            $g.DrawString($text, $font, $brushObj, [float](($W - $sz.Width) / 2), $y)
        }

        Center-Text 'AIO-Temp' $fTitle $white 112
        Center-Text 'CPU TEMP' $fSub $gray 142
        Center-Text 'USB DISPLAY' $fSub $green 158

        $line = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(58, 58, 66), 1)
        $g.DrawLine($line, 28, 200, ($W - 28), 200)
        $line.Dispose()

        Center-Text 'HID 5131:2007' $fTiny $gray 210
        Center-Text 'github.com/Groyz-soft' $fTiny $gray ($H - 30)

        $fTitle.Dispose(); $fSub.Dispose(); $fTiny.Dispose()
        $white.Dispose(); $gray.Dispose(); $green.Dispose()
    }

    $g.Dispose()
    $bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Bmp)
    $bmp.Dispose()
    Write-Host ("OK: {0} ({1}x{2})" -f $Out, $W, $H)
}

New-Banner -W 164 -H 314 -Out (Join-Path $dir 'wizard.bmp')
New-Banner -W 55 -H 55 -Out (Join-Path $dir 'wizard-small.bmp') -Small
