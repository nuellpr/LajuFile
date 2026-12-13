param(
    [string]$PfxPath = $env:WINDOWS_PFX_PATH,
    [string]$PfxPassword = $env:WINDOWS_PFX_PASSWORD,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

function Find-WindowsKitTool([string]$ToolName) {
    $cmd = Get-Command $ToolName -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $kitsRoot = "C:\Program Files (x86)\Windows Kits\10\bin"
    if (-not (Test-Path $kitsRoot)) { return $null }
    return Get-ChildItem -Path $kitsRoot -Filter $ToolName -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\' } |
        Sort-Object FullName -Descending |
        Select-Object -First 1 -ExpandProperty FullName
}

function Resize-Png([string]$SrcPath, [string]$DestPath, [int]$Size) {
    Add-Type -AssemblyName System.Drawing
    $src = [System.Drawing.Image]::FromFile($SrcPath)
    try {
        $bmp = New-Object System.Drawing.Bitmap($Size, $Size)
        try {
            $g = [System.Drawing.Graphics]::FromImage($bmp)
            try {
                $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
                $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
                $g.DrawImage($src, 0, 0, $Size, $Size)
            } finally {
                $g.Dispose()
            }
            $bmp.Save($DestPath, [System.Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $bmp.Dispose()
        }
    } finally {
        $src.Dispose()
    }
}

$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $makeappx = Find-WindowsKitTool "makeappx.exe"
    if (-not $makeappx) {
        throw "makeappx.exe not found in PATH or Windows Kits 10."
    }

    $pkg = (Get-Content -Raw "$root\Cargo.toml" | Select-String 'version = "([^"]+)"').Matches[0].Groups[1].Value
    $msixVersion = "$pkg.0"

    if (-not $SkipBuild) {
        cargo build --release -p lajufile-app --bin lajufile
        if ($LASTEXITCODE -ne 0) { throw "Release build failed" }
    }

    $exePath = "$root\target\release\lajufile.exe"
    if (-not (Test-Path $exePath)) {
        throw "Release binary not found at $exePath"
    }

    $staging = "$root\target\msix-staging"
    if (Test-Path $staging) { Remove-Item -Recurse -Force $staging }
    $assetsOut = "$staging\Assets"
    New-Item -ItemType Directory -Force -Path $assetsOut | Out-Null

    Copy-Item $exePath "$staging\lajufile.exe"
    if (Test-Path "$root\extension") {
        Copy-Item -Recurse -Force "$root\extension" "$staging\extension"
        Remove-Item -Force -ErrorAction SilentlyContinue "$staging\extension\package.ps1"
    }

    $manifest = (Get-Content -Raw "$PSScriptRoot\msix\AppxManifest.xml").Replace("{{VERSION}}", $msixVersion)
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText("$staging\AppxManifest.xml", $manifest, $utf8NoBom)

    $iconSrc = "$root\assets\icons\icon-512.png"
    Resize-Png $iconSrc "$assetsOut\Square44x44Logo.png" 44
    Resize-Png $iconSrc "$assetsOut\Square150x150Logo.png" 150
    Resize-Png $iconSrc "$assetsOut\StoreLogo.png" 50

    $outDir = "$root\dist"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $outMsix = "$outDir\LajuFile-v$pkg-x64.msix"

    & $makeappx pack /o /d $staging /p $outMsix
    if ($LASTEXITCODE -ne 0) { throw "makeappx pack failed" }

    $tempPfx = $null
    try {
        if (-not $PfxPath -and $env:WINDOWS_PFX_BASE64) {
            $tempPfx = Join-Path ([System.IO.Path]::GetTempPath()) "lajufile-msix-$([guid]::NewGuid().ToString('N')).pfx"
            [System.IO.File]::WriteAllBytes($tempPfx, [Convert]::FromBase64String($env:WINDOWS_PFX_BASE64))
            $PfxPath = $tempPfx
        }
        if ($PfxPath) {
            $signtool = Find-WindowsKitTool "signtool.exe"
            if (-not $signtool) { throw "signtool.exe not found for MSIX signing." }
            $ts = if ($env:WINDOWS_TIMESTAMP_URL) { $env:WINDOWS_TIMESTAMP_URL } else { "https://timestamp.digicert.com" }
            $signArgs = @("sign", "/fd", "SHA256", "/tr", $ts, "/td", "SHA256", "/f", $PfxPath)
            if ($PfxPassword) { $signArgs += @("/p", $PfxPassword) }
            $signArgs += $outMsix
            & $signtool @signArgs
            if ($LASTEXITCODE -ne 0) { throw "signtool sign failed" }
            & $signtool verify /pa $outMsix
            if ($LASTEXITCODE -ne 0) { throw "signtool verify failed" }
        }
    } finally {
        if ($tempPfx -and (Test-Path $tempPfx)) {
            Remove-Item -Force $tempPfx -ErrorAction SilentlyContinue
        }
    }

    $sizeMb = [Math]::Round((Get-Item $outMsix).Length / 1MB, 2)
    Write-Host "Built MSIX package: $outMsix ($sizeMb MB, version=$msixVersion)"
} finally {
    Pop-Location
}
