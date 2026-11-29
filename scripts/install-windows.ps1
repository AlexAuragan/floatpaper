[CmdletBinding()]
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Floatpaper'),
    [switch]$FromSource,
    [switch]$SkipFFmpeg,
    [switch]$NoPath,
    [switch]$AdoptLegacy,
    [switch]$NoShortcut
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'windows-install-common.ps1')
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
        Invoke-Checked 'rustup.exe' @('run','stable-x86_64-pc-windows-msvc','cargo','build','--release','--locked','--manifest-path','gui/Cargo.toml','--target-dir','target')
        Invoke-Checked 'rustup.exe' @('run','stable-x86_64-pc-windows-msvc','cargo','build','--release','--locked','--manifest-path','scenes/ascii_ocean/assets/day_clock/Cargo.toml','--target-dir','scenes/ascii_ocean/assets/day_clock/target')
    } finally { Pop-Location }
    $exe = Join-Path $root 'target\release\floatpaper.exe'
} else {
    $exe = Join-Path $root 'floatpaper.exe'
}
$gui = Join-Path (Split-Path -Parent $exe) 'floatpaper-gui.exe'
if (-not (Test-Path -LiteralPath $gui -PathType Leaf)) { throw 'Missing floatpaper-gui.exe' }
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
# Inventory files for manifest-based ownership tracking.
$files = @()
$files += [pscustomobject]@{ Source = $exe; Relative = 'floatpaper.exe'; Replace = $true }
$files += [pscustomobject]@{ Source = $gui; Relative = 'floatpaper-gui.exe'; Replace = $true }
$files += [pscustomobject]@{ Source = (Join-Path $root $helperRelative); Relative = $helperRelative; Replace = $true }
foreach ($directory in @('assets','materials','scenes','docs','wallpapers')) {
    $base = Join-Path $root $directory
    if (-not (Test-Path -LiteralPath $base)) { continue }
    foreach ($file in Get-ChildItem -LiteralPath $base -Recurse -File) {
        $relative = $file.FullName.Substring($source.Length + 1)
        if ($relative -match '(^|\\)target(\\|$)' -or $file.Extension -in @('.mp4','.pdb')) { continue }
        $files += [pscustomobject]@{ Source = $file.FullName; Relative = $relative; Replace = $false }
    }
}
foreach ($name in @('LICENSE','README.md','CHANGELOG.md','scripts\uninstall-windows.ps1','scripts\windows-install-common.ps1')) {
    $file = Join-Path $root $name
    if (Test-Path -LiteralPath $file -PathType Leaf) {
        $files += [pscustomobject]@{ Source = $file; Relative = $name; Replace = $false }
    }
}
$manifestPath = Join-Path $destination '.floatpaper-install.json'
$previous = Read-InstallManifest $destination
if ($null -eq $previous -and (Test-Path -LiteralPath (Join-Path $destination 'floatpaper.exe')) -and -not $AdoptLegacy) {
    throw 'Existing installation has no manifest. Use -AdoptLegacy to register matching files and preserve differing files.'
}
$old = @{}
$pathOwned = $false
if ($null -ne $previous) {
    $pathOwned = [bool]$previous.pathOwned
    foreach ($entry in $previous.files) { $old[$entry.path] = $entry.sha256 }
}
$plan = @()
$next = @{}
foreach ($file in $files) {
    $target = Get-ManagedPath $destination $file.Relative
    $incoming = (Get-FileHash -LiteralPath $file.Source).Hash
    if (Test-Path -LiteralPath $target) {
        $current = (Get-FileHash -LiteralPath $target).Hash
        if ($current -eq $incoming) {
            $next[$file.Relative] = $incoming
            continue
        }
        if (-not $old.ContainsKey($file.Relative) -or $current -ne $old[$file.Relative]) {
            if ($file.Relative -eq 'floatpaper.exe' -or $file.Relative -eq 'floatpaper-gui.exe' -or $file.Relative -eq $helperRelative -or $file.Relative -like 'scripts\*') {
                if (-not ($AdoptLegacy -and $null -eq $previous -and $file.Replace)) {
                    throw "Modified or untracked application file: $target. Back it up before upgrading."
                }
            } else {
                Write-Warning "Preserving modified or untracked file: $target"
                if ($old.ContainsKey($file.Relative)) { $next[$file.Relative] = $old[$file.Relative] }
                continue
            }
        }
    }
    $plan += $file
    $next[$file.Relative] = $incoming
}
# Retain ownership of obsolete files so uninstall can remove unchanged copies.
foreach ($key in $old.Keys) {
    if (-not $next.ContainsKey($key)) { $next[$key] = $old[$key] }
}
foreach ($file in $plan) {
    $target = Get-ManagedPath $destination $file.Relative
    New-Item -ItemType Directory -Path (Split-Path -Parent $target) -Force | Out-Null
    Copy-Item -LiteralPath $file.Source -Destination $target -Force
}
$installedExe = Join-Path $destination 'floatpaper.exe'
$version = (& $installedExe --version)
if ($LASTEXITCODE -ne 0) { throw 'Installed executable version check failed' }
Write-Host $version
Invoke-Checked $installedExe @('validate',(Join-Path $destination 'scenes\sistine\sistine.toml'))
if (-not $NoPath) {
    $userPath = [Environment]::GetEnvironmentVariable('Path','User')
    $entries = @($userPath -split ';' | Where-Object { $_ })
    if ($entries -notcontains $destination) {
        [Environment]::SetEnvironmentVariable('Path', (($entries + $destination) -join ';'), 'User')
        $pathOwned = $true
    }
    if (($env:Path -split ';') -notcontains $destination) { $env:Path += ";$destination" }
}
$manifest = [ordered]@{
    schema = 1
    version = [string]$version
    pathOwned = $pathOwned
    files = @($next.Keys | Sort-Object | ForEach-Object { @{ path = $_; sha256 = $next[$_] } })
}
# Only create a shortcut for the default per-user installation. Never overwrite
# an existing shortcut, and track the hash of the one we create.
$shortcutHash = $null
if ($null -ne $previous -and $previous.PSObject.Properties['shortcutHash']) {
    $shortcutHash = $previous.shortcutHash
}
if (-not $NoShortcut -and $destination.Equals((Join-Path $env:LOCALAPPDATA 'Floatpaper'),[StringComparison]::OrdinalIgnoreCase)) {
    $shortcut = Get-FloatpaperShortcutPath
    if (-not (Test-Path -LiteralPath $shortcut)) {
        $shell = New-Object -ComObject WScript.Shell
        $link = $shell.CreateShortcut($shortcut)
        $link.TargetPath = Join-Path $destination 'floatpaper-gui.exe'
        $link.WorkingDirectory = $destination
        $link.Description = 'Floatpaper wallpaper browser'
        $link.Save()
        $shortcutHash = Get-ManagedFileHash $shortcut
    }
}
$manifest['shortcutHash'] = $shortcutHash
Save-InstallManifest $destination $manifest
if (-not (Test-Path -LiteralPath (Join-Path $env:SystemRoot 'System32\mfplat.dll'))) {
    Write-Warning 'Media Foundation is missing. Enable the Media Feature Pack for Windows N before using play.'
}
Write-Host "Installed Floatpaper at $destination"
Write-Host ('Try: floatpaper preview "{0}\scenes\sistine\sistine.toml"' -f $destination)
