<#
.SYNOPSIS
    Copia la carpeta valve/ de la instalación de Half-Life del usuario a assets/valve
    y genera docs/assets-manifest.txt con tamaños + SHA256.

.DESCRIPTION
    Solo usa la copia legítima de Steam del usuario. No descarga nada.
    Steam NO se modifica: se trabaja sobre una copia local ignorada por git.

.PARAMETER SteamHL
    Ruta raíz de Half-Life (la que contiene valve/, hl.exe, hw.dll...).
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
    throw "No parece una instalacion de Half-Life valida: $src"
}

New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dst) | Out-Null
Write-Host "Copiando $src -> $dst"
robocopy $src $dst /E /R:2 /W:2 /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy fallo con codigo $LASTEXITCODE" }

Write-Host "Calculando SHA256 (puede tardar)..."
$lines = New-Object System.Collections.Generic.List[string]
$lines.Add('# Manifiesto de assets locales (SOLO hashes; los archivos no se versionan)')
$lines.Add('# Generado: ' + (Get-Date -Format 'yyyy-MM-dd HH:mm:ss K'))
$lines.Add('# Fuente: ' + $SteamHL)
$lines.Add('# Algoritmo: SHA256')
$lines.Add('# Formato: <sha256>  <tamano_bytes>  <ruta_relativa>')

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
Write-Host ("Listo: {0} ficheros, {1:N1} MB. Manifiesto: {2}" -f $files.Count, ($total / 1MB), $manifest)
