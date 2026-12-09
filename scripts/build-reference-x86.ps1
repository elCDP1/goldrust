# Builds the 32-bit MSVC reference tree: hlsdk-portable (hl.dll / client.dll)
# and, when SDL2 x86 development files are available, Xash3D FWGS (xash.exe).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-reference-x86.ps1
#   powershell ... -File scripts/build-reference-x86.ps1 -GameOnly
#   powershell ... -File scripts/build-reference-x86.ps1 -Sdl2Path C:\SDL2\x86
#
# Output:
#   vendor/hlsdk-portable/build-msvc-x86/   hl.dll, client.dll
#   build/hlsdk-stage-x86/valve/            installed game DLLs
#   vendor/xash3d-fwgs/build-msvc-x86/      xash.exe (only with SDL2 x86)
#
# Nothing is copied into the Steam installation and no Valve asset is touched.
# The script stops at the first missing prerequisite and prints it.

param(
    [string]$Sdl2Path = $env:SDL2_DIR,
    # waf's MSVC detection matches the toolset version string, not the product
    # name. Pass e.g. -MsvcVersion "msvc 17.14" when detection fails.
    [string]$MsvcVersion = '',
    # Reuse the existing configure result instead of re-running it.
    [switch]$NoConfigure,
    [switch]$GameOnly
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot

function Find-VcVars32 {
    $candidates = @(
        'C:\BuildTools\VC\Auxiliary\Build\vcvars32.bat',
        (Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars32.bat'),
        (Join-Path ${env:ProgramFiles} 'Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars32.bat')
    )
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        $found = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($found) {
            $candidates += (Join-Path $found 'VC\Auxiliary\Build\vcvars32.bat')
        }
    }
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path $candidate)) { return $candidate }
    }
    throw 'vcvars32.bat not found: install the MSVC x86 build tools and the Windows SDK.'
}

function Import-VcEnv([string]$VcVars) {
    $lines = & cmd.exe /d /c "call `"$VcVars`" >nul 2>&1 && set"
    if ($LASTEXITCODE -ne 0) { throw "vcvars32 failed: $VcVars" }
    foreach ($line in $lines) {
        if ($line -match '^([^=]+)=(.*)$') {
            Set-Item -Path ("env:" + $Matches[1]) -Value $Matches[2]
        }
    }
}

$VcVars = Find-VcVars32
Write-Host "reference-x86: MSVC environment from $VcVars"
Import-VcEnv $VcVars

$cl = Get-Command cl.exe -ErrorAction SilentlyContinue
if (-not $cl) { throw 'cl.exe is not on PATH after vcvars32.' }
Write-Host "reference-x86: cl.exe at $($cl.Source)"

$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) { throw 'python is not on PATH (needed for waf).' }

# --- game DLLs -------------------------------------------------------------
Push-Location (Join-Path $Root 'vendor/hlsdk-portable')
try {
    Write-Host 'reference-x86: configuring hlsdk-portable for x86'
    $msvcArgs = @()
    if ($MsvcVersion) { $msvcArgs += @("--msvc_version=$MsvcVersion") }
    if (-not $NoConfigure) {
        & $python.Source ./waf configure -T release @msvcArgs --msvc_targets=x86 --out=build-msvc-x86
        if ($LASTEXITCODE -ne 0) { throw 'hlsdk-portable configure failed.' }
    }

    Write-Host 'reference-x86: building hlsdk-portable'
    & $python.Source ./waf build -j $env:NUMBER_OF_PROCESSORS
    if ($LASTEXITCODE -ne 0) { throw 'hlsdk-portable build failed.' }

    $destdir = Join-Path $Root 'build/hlsdk-stage-x86'
    & $python.Source ./waf install "--destdir=$destdir"
    if ($LASTEXITCODE -ne 0) { throw 'hlsdk-portable install failed.' }
}
finally {
    Pop-Location
}

# --- engine ----------------------------------------------------------------
if ($GameOnly) {
    Write-Host 'reference-x86: engine skipped (-GameOnly)'
    exit 0
}

if (-not $Sdl2Path -or -not (Test-Path (Join-Path $Sdl2Path 'include'))) {
    Write-Host 'reference-x86: BLOCKED: no SDL2 x86 development tree.'
    Write-Host 'reference-x86: the engine needs include\, lib\x86\ and SDL2.dll for x86.'
    Write-Host 'reference-x86: install SDL2-devel-*-VC.zip (32-bit) and pass -Sdl2Path, or set SDL2_DIR.'
    exit 2
}

Push-Location (Join-Path $Root 'vendor/xash3d-fwgs')
try {
    Write-Host 'reference-x86: configuring Xash3D FWGS for x86'
    $msvcArgs = @()
    if ($MsvcVersion) { $msvcArgs += @("--msvc_version=$MsvcVersion") }
    if (-not $NoConfigure) {
        & $python.Source ./waf configure --out=build-msvc-x86 -T release @msvcArgs --msvc_targets=x86 `
            --sdl2=$Sdl2Path --disable-gl --enable-soft --disable-werror --enable-dedicated
        if ($LASTEXITCODE -ne 0) { throw 'Xash3D configure failed.' }
    }

    Write-Host 'reference-x86: building Xash3D FWGS'
    & $python.Source ./waf build -j $env:NUMBER_OF_PROCESSORS
    if ($LASTEXITCODE -ne 0) { throw 'Xash3D build failed.' }
}
finally {
    Pop-Location
}

Write-Host 'reference-x86: done'
