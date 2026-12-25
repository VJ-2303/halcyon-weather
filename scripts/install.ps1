<#
.SYNOPSIS
  Halcyon Weather - Windows installer (per-user, no admin needed).

.DESCRIPTION
  Installs halcyon-weather.exe to %LOCALAPPDATA%\Programs\HalcyonWeather and
  creates a Start Menu shortcut ("Halcyon Weather").

.PARAMETER BinaryPath
  Path to a locally built halcyon-weather.exe / halcyon-app.exe to install.
  If omitted, a previously built binary in this repo is used if present,
  otherwise the latest GitHub release is downloaded.

.PARAMETER Repo
  GitHub repository ("owner/repo") to download from. Defaults to the
  HALCYON_REPO environment variable.

.PARAMETER Uninstall
  Remove the installed app and Start Menu shortcut.

.EXAMPLE
  .\scripts\install.ps1
  HALCYON_REPO=owner/repo .\scripts\install.ps1
  .\scripts\install.ps1 -BinaryPath .\target\release\halcyon-app.exe
  .\scripts\install.ps1 -Uninstall
#>
[CmdletBinding()]
param(
    [string]$BinaryPath,
    [string]$Repo = $env:HALCYON_REPO,
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"

$AppName   = "halcyon-weather"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\HalcyonWeather"
$ExePath    = Join-Path $InstallDir "$AppName.exe"
$Shortcut   = Join-Path ([Environment]::GetFolderPath("Programs")) "Halcyon Weather.lnk"
$RepoRoot   = Split-Path -Parent $PSScriptRoot

if ($Uninstall) {
    if (Test-Path $InstallDir) { Remove-Item $InstallDir -Recurse -Force }
    if (Test-Path $Shortcut)   { Remove-Item $Shortcut -Force }
    Write-Host "Halcyon Weather removed."
    return
}

# --- Locate or download the binary -----------------------------------------
$Src = $null
$DownloadDir = $null
if ($BinaryPath) {
    $Src = (Resolve-Path $BinaryPath).Path
} elseif (Test-Path (Join-Path $RepoRoot "target\release\halcyon-app.exe")) {
    $Src = (Resolve-Path (Join-Path $RepoRoot "target\release\halcyon-app.exe")).Path
} elseif (Test-Path (Join-Path $RepoRoot "halcyon-weather.exe")) {
    $Src = (Resolve-Path (Join-Path $RepoRoot "halcyon-weather.exe")).Path
} else {
    if (-not $Repo) {
        throw "No local binary found and -Repo / HALCYON_REPO is not set. " +
              "Usage: `$env:HALCYON_REPO='owner/repo'; .\scripts\install.ps1"
    }
    $DownloadDir = Join-Path $env:TEMP "halcyon-weather-download"
    New-Item -ItemType Directory -Force -Path $DownloadDir | Out-Null
    $Src = Join-Path $DownloadDir "$AppName.exe"
    Write-Host "Downloading latest $AppName from github.com/$Repo ..."
    Invoke-WebRequest -Uri "https://github.com/$Repo/releases/latest/download/$AppName.exe" -OutFile $Src
    foreach ($f in @("LICENSE", "LICENSE-chatcn")) {
        try {
            Invoke-WebRequest -Uri "https://github.com/$Repo/releases/latest/download/$f" `
                -OutFile (Join-Path $DownloadDir $f) -ErrorAction Stop
        } catch { Write-Warning "Could not download $f (continuing)." }
    }
}

# --- Install ----------------------------------------------------------------
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $Src $ExePath -Force

# License notices always ship with the app (GPL + chatcn print license).
foreach ($f in @("LICENSE", "LICENSE-chatcn")) {
    $local = Join-Path $RepoRoot $f
    if (-not (Test-Path $local)) { $local = Join-Path (Join-Path $RepoRoot "assets") $f }
    if ($DownloadDir -and (Test-Path (Join-Path $DownloadDir $f))) {
        $local = Join-Path $DownloadDir $f
    }
    if (Test-Path $local) { Copy-Item $local (Join-Path $InstallDir $f) -Force }
}

# Start Menu shortcut.
$Shell = New-Object -ComObject WScript.Shell
$Link = $Shell.CreateShortcut($Shortcut)
$Link.TargetPath = $ExePath
$Link.WorkingDirectory = $InstallDir
$Link.Description = "Halcyon Weather"
$Link.Save()

if ($DownloadDir -and (Test-Path $DownloadDir)) {
    Remove-Item $DownloadDir -Recurse -Force
}

Write-Host "Installed: $ExePath"
Write-Host "Launch:    Start Menu -> Halcyon Weather"
