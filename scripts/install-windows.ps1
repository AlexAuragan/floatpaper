[CmdletBinding()]
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Floatpaper'),
    [switch]$FromSource,
    [switch]$SkipFFmpeg,
    [switch]$NoPath
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
function Invoke-Checked {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program exited with code $LASTEXITCODE" }
}
function Refresh-Path {
    $parts = @($env:Path, [Environment]::GetEnvironmentVariable('Path','Machine'),
        [Environment]::GetEnvironmentVariable('Path','User'),
        (Join-Path $env:USERPROFILE '.cargo\bin'),
        (Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links'))
    $env:Path = ($parts | Where-Object { $_ }) -join ';'
}
function Find-FFmpeg {
    $command = Get-Command ffmpeg.exe -CommandType Application -ErrorAction SilentlyContinue
    if ($null -eq $command) { return $false }
    $encoders = & $command.Source -hide_banner -encoders
    if ($LASTEXITCODE -ne 0) { throw "FFmpeg encoder listing failed ($LASTEXITCODE)" }
    return [bool]($encoders -match '\blibx264\b')
}
function Install-Package {
    param([string]$Id, [string[]]$Extra = @())
    if (-not (Get-Command winget.exe -CommandType Application -ErrorAction SilentlyContinue)) {
        throw "WinGet is required to install $Id. Install App Installer or install the dependency manually."
    }
    Invoke-Checked 'winget.exe' (@('install','--id',$Id,'--exact','--accept-package-agreements','--accept-source-agreements') + $Extra)
    Refresh-Path
}
$destination = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
$source = [IO.Path]::GetFullPath($root).TrimEnd('\')
if ($destination.Equals($source,[StringComparison]::OrdinalIgnoreCase) -or
    $destination.StartsWith($source + '\',[StringComparison]::OrdinalIgnoreCase) -or
    $source.StartsWith($destination + '\',[StringComparison]::OrdinalIgnoreCase)) {
    throw 'InstallDir must be separate from the source or bundle directory.'
}
Refresh-Path
if ($FromSource) {
    if (-not (Test-Path -LiteralPath (Join-Path $root 'Cargo.toml') -PathType Leaf)) {
        throw '-FromSource requires a source checkout.'
    }
    if (-not (Get-Command rustup.exe -CommandType Application -ErrorAction SilentlyContinue)) {
        Install-Package 'Rustlang.Rustup'
    }
    if (-not (Get-Command rustup.exe -CommandType Application -ErrorAction SilentlyContinue)) {
        throw 'Rustup not visible on PATH. Reopen PowerShell and retry.'
    }
    $vswhere = Join-Path ([Environment]::GetEnvironmentVariable('ProgramFiles(x86)')) 'Microsoft Visual Studio\Installer\vswhere.exe'
    $toolchain = @()
    if (Test-Path -LiteralPath $vswhere) {
        $toolchain = @(& $vswhere -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
        if ($LASTEXITCODE -ne 0) { throw "vswhere failed ($LASTEXITCODE)" }
    }
    if ($toolchain.Count -eq 0) {
        Install-Package 'Microsoft.VisualStudio.2022.BuildTools' @('--override','--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
        Write-Host 'C++ build tools installation completed. A restart may be required.'
    }
    Invoke-Checked 'rustup.exe' @('toolchain','install','stable-x86_64-pc-windows-msvc')
    Push-Location $root
    try {
        Invoke-Checked 'rustup.exe' @('run','stable-x86_64-pc-windows-msvc','cargo','build','--release','--locked')
        Invoke-Checked 'rustup.exe' @('run','stable-x86_64-pc-windows-msvc','cargo','build','--release','--locked','--manifest-path','scenes/ascii_ocean/assets/day_clock/Cargo.toml','--target-dir','scenes/ascii_ocean/assets/day_clock/target')
    } finally { Pop-Location }
    $exe = Join-Path $root 'target\release\floatpaper.exe'
} else {
    $exe = Join-Path $root 'floatpaper.exe'
}
$helperRelative = 'scenes\ascii_ocean\assets\day_clock\target\release\day_clock.exe'
foreach ($relative in @('assets','materials','scenes')) {
    if (-not (Test-Path -LiteralPath (Join-Path $root $relative) -PathType Container)) {
        throw "Missing bundle directory: $relative"
    }
}
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw 'Missing floatpaper.exe. Extract the complete release bundle or use -FromSource in a checkout.'
}
if (-not (Test-Path -LiteralPath (Join-Path $root $helperRelative) -PathType Leaf)) {
    throw 'Missing ASCII Ocean day-clock helper executable.'
}
if (-not $SkipFFmpeg) {
    if (-not (Find-FFmpeg)) {
        Install-Package 'Gyan.FFmpeg'
        if (-not (Find-FFmpeg)) {
            throw 'FFmpeg with libx264 is not visible on PATH. Reopen PowerShell and retry.'
        }
    }
    Write-Host 'FFmpeg with libx264 is available.'
}
# Never overwrite differing user scene files. Check all conflicts first.
$files = @()
$files += [pscustomobject]@{ Source = $exe; Relative = 'floatpaper.exe'; Replace = $true }
$files += [pscustomobject]@{ Source = (Join-Path $root $helperRelative); Relative = $helperRelative; Replace = $true }
foreach ($directory in @('assets','materials','scenes','docs')) {
    $base = Join-Path $root $directory
    if (-not (Test-Path -LiteralPath $base)) { continue }
    foreach ($file in Get-ChildItem -LiteralPath $base -Recurse -File) {
        $relative = $file.FullName.Substring($source.Length + 1)
        if ($relative -match '(^|\\)target(\\|$)' -or $file.Extension -in @('.mp4','.pdb')) { continue }
        $files += [pscustomobject]@{ Source = $file.FullName; Relative = $relative; Replace = $false }
    }
}
foreach ($name in @('LICENSE','README.md')) {
    $file = Join-Path $root $name
    if (Test-Path -LiteralPath $file -PathType Leaf) {
        $files += [pscustomobject]@{ Source = $file; Relative = $name; Replace = $false }
    }
}
foreach ($file in $files) {
    $target = Join-Path $destination $file.Relative
    if ((Test-Path -LiteralPath $target) -and -not $file.Replace) {
        if ((Get-FileHash -LiteralPath $target).Hash -ne (Get-FileHash -LiteralPath $file.Source).Hash) {
            throw "Existing file differs: $target. Back it up or choose another InstallDir."
        }
    }
}
foreach ($file in $files) {
    $target = Join-Path $destination $file.Relative
    if (Test-Path -LiteralPath $target) {
        if ((Get-FileHash -LiteralPath $target).Hash -eq (Get-FileHash -LiteralPath $file.Source).Hash) { continue }
    }
    New-Item -ItemType Directory -Path (Split-Path -Parent $target) -Force | Out-Null
    Copy-Item -LiteralPath $file.Source -Destination $target -Force
}
Invoke-Checked (Join-Path $destination 'floatpaper.exe') @('--version')
Invoke-Checked (Join-Path $destination 'floatpaper.exe') @('validate',(Join-Path $destination 'scenes\sistine\sistine.toml'))
if (-not $NoPath) {
    $userPath = [Environment]::GetEnvironmentVariable('Path','User')
    $entries = @($userPath -split ';' | Where-Object { $_ })
    if ($entries -notcontains $destination) {
        [Environment]::SetEnvironmentVariable('Path', (($entries + $destination) -join ';'), 'User')
    }
    if (($env:Path -split ';') -notcontains $destination) { $env:Path += ";$destination" }
}
if (-not (Test-Path -LiteralPath (Join-Path $env:SystemRoot 'System32\mfplat.dll'))) {
    Write-Warning 'Media Foundation is missing. Enable the Media Feature Pack for Windows N before using play.'
}
Write-Host "Installed Floatpaper at $destination"
Write-Host ('Try: floatpaper preview "{0}\scenes\sistine\sistine.toml"' -f $destination)
