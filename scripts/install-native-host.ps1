<#
.SYNOPSIS
    Registers the VeloDM Native Messaging Host manifests for Chrome, Edge, Brave, and Firefox/Zen under HKCU.
.PARAMETER ExtensionId
    The 32-character Chromium extension ID of the loaded VeloDM browser extension.
.PARAMETER FirefoxExtensionId
    The Gecko add-on ID for Firefox / Zen Browser (default: velodm@local.ext).
.PARAMETER HostExePath
    Optional explicit path to velodm-native-host.exe. Automatically detects dist/release/debug builds if omitted.
#>
param(
    [Parameter(Mandatory = $false)]
    [string]$ExtensionId = "gmdpibidmbjhdajmoidiihcoppjeegci",

    [Parameter(Mandatory = $false)]
    [string]$FirefoxExtensionId = "velodm@local.ext",

    [Parameter(Mandatory = $false)]
    [string]$HostExePath = ""
)

$ErrorActionPreference = "Stop"

$HostName = "com.velodm.native"
$ProjectRoot = Split-Path -Parent $PSScriptRoot

if ([string]::IsNullOrWhiteSpace($HostExePath)) {
    $candidates = @(
        (Join-Path $ProjectRoot "dist\velodm-native-host.exe"),
        (Join-Path $ProjectRoot "src-tauri\target\release\velodm-native-host.exe"),
        (Join-Path $ProjectRoot "src-tauri\target\debug\velodm-native-host.exe")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) {
            $HostExePath = (Resolve-Path $c).Path
            break
        }
    }
}

if ([string]::IsNullOrWhiteSpace($HostExePath) -or -not (Test-Path $HostExePath)) {
    Write-Error "velodm-native-host.exe bulunamadi. Once 'cargo build --release --bin velodm-native-host' calistirin veya -HostExePath verin."
    exit 1
}

$ManifestDir = Join-Path $env:LOCALAPPDATA "VeloDM"
if (-not (Test-Path $ManifestDir)) {
    New-Item -ItemType Directory -Path $ManifestDir -Force | Out-Null
}

# 1. Chromium (Chrome / Edge / Brave) Manifest
$ChromiumManifestPath = Join-Path $ManifestDir "$HostName.json"
$ChromiumManifestObj = [ordered]@{
    name            = $HostName
    description     = "VeloDM Native Messaging Host"
    path            = $HostExePath
    type            = "stdio"
    allowed_origins = @(
        "chrome-extension://$ExtensionId/"
    )
}
$ChromiumJson = $ChromiumManifestObj | ConvertTo-Json -Depth 4
[System.IO.File]::WriteAllText($ChromiumManifestPath, $ChromiumJson, [System.Text.UTF8Encoding]::new($false))
Write-Host "Chromium manifest olusturuldu: $ChromiumManifestPath" -ForegroundColor Green

$ChromiumTargets = @(
    @{ Browser = "Google Chrome"; Path = "HKCU:\Software\Google\Chrome\NativeMessagingHosts\$HostName" },
    @{ Browser = "Microsoft Edge"; Path = "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\$HostName" },
    @{ Browser = "Brave Browser"; Path = "HKCU:\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\$HostName" }
)

foreach ($target in $ChromiumTargets) {
    if (-not (Test-Path $target.Path)) {
        New-Item -Path $target.Path -Force | Out-Null
    }
    Set-ItemProperty -Path $target.Path -Name "(Default)" -Value $ChromiumManifestPath
    Write-Host "Kayit eklendi [$($target.Browser)]: $($target.Path)" -ForegroundColor Cyan
}

# 2. Mozilla / Gecko (Firefox & Zen Browser) Manifest (ONLY allowed_extensions)
$FirefoxManifestPath = Join-Path $ManifestDir "$HostName.firefox.json"
$FirefoxManifestObj = [ordered]@{
    name               = $HostName
    description        = "VeloDM Native Messaging Host"
    path               = $HostExePath
    type               = "stdio"
    allowed_extensions = @(
        $FirefoxExtensionId
    )
}
$FirefoxJson = $FirefoxManifestObj | ConvertTo-Json -Depth 4
[System.IO.File]::WriteAllText($FirefoxManifestPath, $FirefoxJson, [System.Text.UTF8Encoding]::new($false))
Write-Host "Mozilla manifest olusturuldu: $FirefoxManifestPath" -ForegroundColor Green

$MozillaRegPath = "HKCU:\Software\Mozilla\NativeMessagingHosts\$HostName"
if (-not (Test-Path $MozillaRegPath)) {
    New-Item -Path $MozillaRegPath -Force | Out-Null
}
Set-ItemProperty -Path $MozillaRegPath -Name "(Default)" -Value $FirefoxManifestPath
Write-Host "Kayit eklendi [Firefox / Zen Browser]: $MozillaRegPath" -ForegroundColor Cyan

Write-Host "`nTamamlandi! VeloDM Native Messaging Host Chrome, Edge, Brave, Firefox ve Zen Browser icin kaydedildi." -ForegroundColor Green
