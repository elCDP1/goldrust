<#
.SYNOPSIS
    Copies the valve/ directory from the user's Half-Life installation to
    assets/valve and generates docs/assets-manifest.txt with sizes + SHA256.

.DESCRIPTION
    Uses only the user's legitimate Steam copy. Downloads nothing.
    Steam is NOT modified: work happens on a local copy ignored by Git.

.PARAMETER SteamHL
    Half-Life root path (the directory that contains valve/, hl.exe, hw.dll...).
#>
param(
    [string]$SteamHL = "C:\Program Files (x86)\Steam\steamapps\common\Half-Life"
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path $SteamHL 'valve'
$dst = Join-Path $root 'assets\valve'
$manifest = Join-Path $root 'docs\assets-manifest.txt'

if (-not (Test-Path (Join-Path $src 'liblist.gam'))) {
    throw "Not a valid Half-Life installation: $src"
}

New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dst) | Out-Null
Write-Host "Copying $src -> $dst"
robocopy $src $dst /E /R:2 /W:2 /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy failed with code $LASTEXITCODE" }

Write-Host "Computing SHA256 (this can take a while)..."
$lines = New-Object System.Collections.Generic.List[string]
$lines.Add('# Local asset manifest (HASHES ONLY; files are not versioned)')
$lines.Add('# Generated: ' + (Get-Date -Format 'yyyy-MM-dd HH:mm:ss K'))
$lines.Add('# Source: ' + $SteamHL)
$lines.Add('# Algorithm: SHA256')
$lines.Add('# Format: <sha256>  <size_bytes>  <relative_path>')

$files = Get-ChildItem $dst -Recurse -File | Sort-Object FullName
foreach ($f in $files) {
    $h = (Get-FileHash $f.FullName -Algorithm SHA256).Hash
    $rel = $f.FullName.Substring($dst.Length + 1).Replace('\', '/')
    $lines.Add("$h  $($f.Length)  valve/$rel")
}
foreach ($b in 'hl.exe','hw.dll','sw.dll','valve\dlls\hl.dll','valve\cl_dlls\client.dll','valve\steam.inf') {
    $p = Join-Path $SteamHL $b
    if (Test-Path $p) {
        $fi = Get-Item $p
        $h = (Get-FileHash $p -Algorithm SHA256).Hash
        $lines.Add("$h  $($fi.Length)  $($b.Replace('\', '/'))")
    }
}
$lines | Set-Content -Encoding utf8 $manifest

$total = ($files | Measure-Object Length -Sum).Sum
Write-Host ("Done: {0} files, {1:N1} MB. Manifest: {2}" -f $files.Count, ($total / 1MB), $manifest)
