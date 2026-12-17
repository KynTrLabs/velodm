<#
.SYNOPSIS
    Downloads yt-dlp.exe and ffmpeg.exe and places them in src-tauri/binaries with Tauri sidecar naming.
#>
$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$BinDir = Join-Path $ProjectRoot "src-tauri\binaries"
if (-not (Test-Path $BinDir)) {
    New-Item -ItemType Directory -Path $BinDir -Force | Out-Null
}

$TargetTriple = "x86_64-pc-windows-msvc"
$YtDlpDest = Join-Path $BinDir "yt-dlp-$TargetTriple.exe"
$FfmpegDest = Join-Path $BinDir "ffmpeg-$TargetTriple.exe"

Write-Host "[1/2] yt-dlp.exe indiriliyor..." -ForegroundColor Cyan
$YtDlpUrl = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
Invoke-WebRequest -Uri $YtDlpUrl -OutFile $YtDlpDest -UseBasicParsing
Write-Host "  -> Kaydedildi: $YtDlpDest" -ForegroundColor Green

Write-Host "[2/2] ffmpeg.exe indiriliyor (BtbN/FFmpeg-Builds)..." -ForegroundColor Cyan
$FfmpegZipUrl = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"
$TempDir = Join-Path $env:TEMP ("velodm_ffmpeg_" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $TempDir -Force | Out-Null
$ZipPath = Join-Path $TempDir "ffmpeg.zip"

try {
    Invoke-WebRequest -Uri $FfmpegZipUrl -OutFile $ZipPath -UseBasicParsing
    Expand-Archive -Path $ZipPath -DestinationPath $TempDir -Force
    $FoundFfmpeg = Get-ChildItem -Path $TempDir -Filter "ffmpeg.exe" -Recurse | Select-Object -First 1
    if (-not $FoundFfmpeg) {
        throw "ffmpeg.exe arsiv icinde bulunamadi."
    }
    Copy-Item -Path $FoundFfmpeg.FullName -Destination $FfmpegDest -Force
    Write-Host "  -> Kaydedildi: $FfmpegDest" -ForegroundColor Green
} finally {
    if (Test-Path $TempDir) {
        Remove-Item -Path $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Write-Host "`nSidecar dogrulamasi:" -ForegroundColor Cyan
& $YtDlpDest --version
& $FfmpegDest -version | Select-Object -First 1
Write-Host "`nTum medya sidecar ikilileri hazir!" -ForegroundColor Green
