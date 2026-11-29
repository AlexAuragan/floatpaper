# Shared safety checks for installer and uninstaller. PowerShell 5.1 compatible.
function Get-ManagedPath {
    param([string]$Root, [string]$Relative)
    if ([IO.Path]::IsPathRooted($Relative) -or $Relative -match '(^|[\\/])\.\.?([\\/]|$)' -or $Relative -match '[:*?"<>|]') {
        throw "Invalid managed path: $Relative"
    }
    $rootFull = [IO.Path]::GetFullPath($Root).TrimEnd('\')
    $full = [IO.Path]::GetFullPath((Join-Path $rootFull $Relative))
    if (-not $full.StartsWith($rootFull + '\',[StringComparison]::OrdinalIgnoreCase)) {
        throw "Managed path escapes installation: $Relative"
    }
    # Never follow junctions or symbolic links in the destination tree.
    $cursor = $full
    while ($cursor) {
        if (Test-Path -LiteralPath $cursor) {
            $item = Get-Item -LiteralPath $cursor -Force
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw "Reparse point in managed path: $cursor"
            }
        }
        $parent = Split-Path -Parent $cursor
        if ($parent -eq $cursor) { break }
        $cursor = $parent
    }
    return $full
}
function Read-InstallManifest {
    param([string]$Root)
    $path = Get-ManagedPath $Root '.floatpaper-install.json'
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { return $null }
    $manifest = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    if ($manifest.schema -ne 1 -or $manifest.pathOwned -isnot [bool]) { throw 'Invalid installation manifest' }
    $seen = @{}
    foreach ($entry in $manifest.files) {
        $null = Get-ManagedPath $Root $entry.path
        if ($entry.path -eq '.floatpaper-install.json' -or $entry.sha256 -notmatch '^[0-9A-Fa-f]{64}$' -or $seen.ContainsKey($entry.path)) {
            throw "Invalid manifest entry: $($entry.path)"
        }
        $seen[$entry.path] = $true
    }
    return $manifest
}
# Read-only hashing must also work when the caller uses -WhatIf.
# Use the literal filesystem path directly rather than the PS 5.1
# Get-FileHash provider resolution, which inherits WhatIfPreference.
function Get-ManagedFileHash {
    param([string]$Path)
    $stream = [IO.File]::OpenRead($Path)
    try {
        $sha = [Security.Cryptography.SHA256]::Create()
        try {
            return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-','')
        } finally { $sha.Dispose() }
    } finally { $stream.Dispose() }
}
function Save-InstallManifest {
    param([string]$Root, $Manifest)
    $path = Get-ManagedPath $Root '.floatpaper-install.json'
    $temp = Join-Path $Root ('.manifest-' + [Guid]::NewGuid().ToString('N') + '.tmp')
    try {
        $Manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $temp -Encoding UTF8
        if (Test-Path -LiteralPath $path) {
            # Windows PowerShell 5.1 marshals a null string argument as
            # an empty path. Supply a real, unique backup path instead.
            $backup = Join-Path $Root ('.manifest-' + [Guid]::NewGuid().ToString('N') + '.bak')
            [IO.File]::Replace($temp,$path,$backup)
            Remove-Item -LiteralPath $backup -Force
        } else {
            [IO.File]::Move($temp,$path)
        }
    } finally {
        if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Force }
    }
}

function Get-FloatpaperShortcutPath {
    $programs = [Environment]::GetFolderPath('Programs')
    if (-not $programs) { throw 'Current-user Start menu folder is unavailable' }
    return Get-ManagedPath $programs 'Floatpaper.lnk'
}
