[CmdletBinding()]
param([string]$OutputDir = (Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'))
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target\release\floatpaper.exe'
$helper = 'scenes\ascii_ocean\assets\day_clock\target\release\day_clock.exe'
foreach ($file in @($exe,(Join-Path $root $helper))) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Build first; missing $file" }
}
New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
$stage = Join-Path ([IO.Path]::GetTempPath()) ('floatpaper-package-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
try {
    Copy-Item -LiteralPath $exe -Destination $stage
    foreach ($dir in @('assets','materials','scenes','docs','scripts')) {
        $base = Join-Path $root $dir
        foreach ($file in Get-ChildItem -LiteralPath $base -Recurse -File) {
            $relative = $file.FullName.Substring($root.Length + 1)
            if ($relative -match '(^|\\)target(\\|$)' -or $file.Extension -in @('.mp4','.pdb')) { continue }
            $target = Join-Path $stage $relative
            New-Item -ItemType Directory -Path (Split-Path -Parent $target) -Force | Out-Null
            Copy-Item -LiteralPath $file.FullName -Destination $target
        }
    }
    $target = Join-Path $stage $helper
    New-Item -ItemType Directory -Path (Split-Path -Parent $target) -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $root $helper) -Destination $target
    foreach ($name in @('LICENSE','README.md')) { Copy-Item -LiteralPath (Join-Path $root $name) -Destination $stage }
    $versionText = & $exe --version
    if ($LASTEXITCODE -ne 0 -or $versionText -notmatch '^floatpaper ([0-9A-Za-z.+-]+)
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -Force
    Write-Host "Created $archive"
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
) { throw 'Cannot determine package version' }
    $version = $Matches[1]
    $archive = Join-Path $OutputDir "floatpaper-$version-windows-x64.zip"
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -Force
    Write-Host "Created $archive"
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
