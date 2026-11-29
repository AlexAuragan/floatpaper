[CmdletBinding(SupportsShouldProcess)]
param([string]$InstallDir)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (-not $InstallDir) { $InstallDir = Split-Path -Parent $PSScriptRoot }
. (Join-Path $PSScriptRoot 'windows-install-common.ps1')
$destination = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
$manifest = Read-InstallManifest $destination
if ($null -eq $manifest) { throw 'No installation manifest. Refusing to delete untracked files.' }
$remove = @()
foreach ($entry in $manifest.files) {
    $target = Get-ManagedPath $destination $entry.path
    if (-not (Test-Path -LiteralPath $target)) { continue }
    if ((Get-ManagedFileHash $target) -eq $entry.sha256) {
        $remove += $target
    } else { Write-Warning "Preserving modified file: $target" }
}
if ($PSCmdlet.ShouldProcess($destination,'Remove unchanged Floatpaper installation files and owned PATH entry')) {
    # Delete executables first so a running application fails before asset removal.
    $remove = @($remove | Sort-Object @{Expression={if ($_ -like '*.exe') {0} else {1}}})
    foreach ($target in $remove) { Remove-Item -LiteralPath $target -Force }
    if ($manifest.pathOwned) {
        $userPath = [Environment]::GetEnvironmentVariable('Path','User')
        $entries = @($userPath -split ';' | Where-Object { $_ -and $_ -ne $destination })
        [Environment]::SetEnvironmentVariable('Path',($entries -join ';'),'User')
        $env:Path = (($env:Path -split ';' | Where-Object { $_ -and $_ -ne $destination }) -join ';')
    }
    if ($manifest.PSObject.Properties['shortcutHash'] -and $manifest.shortcutHash -match '^[0-9A-Fa-f]{64}
    # Do not recursively remove directories: they may hold user data.
    Write-Host 'Floatpaper managed files removed. Modified and untracked files, trust records and external dependencies were preserved.'
}
 -and
        $destination.Equals((Join-Path $env:LOCALAPPDATA 'Floatpaper'),[StringComparison]::OrdinalIgnoreCase)) {
        $shortcut = Get-FloatpaperShortcutPath
        if (Test-Path -LiteralPath $shortcut -PathType Leaf) {
            if ((Get-ManagedFileHash $shortcut) -eq $manifest.shortcutHash) {
                Remove-Item -LiteralPath $shortcut -Force
            } else { Write-Warning "Preserving modified shortcut: $shortcut" }
        }
    }
    Remove-Item -LiteralPath (Join-Path $destination '.floatpaper-install.json') -Force
    # Do not recursively remove directories: they may hold user data.
    Write-Host 'Floatpaper managed files removed. Modified and untracked files, trust records and external dependencies were preserved.'
}
