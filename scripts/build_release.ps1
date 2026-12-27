<#
.SYNOPSIS
    Сборка release-версии Volna и установщика Windows (NSIS).
.DESCRIPTION
    Выполняет:
      1. Проверку/загрузку libmpv-2.dll в runtime/
      2. cargo build --release (CARGO_TARGET_DIR=target_build)
      3. Проверку артефактов и генерацию SHA256SUMS.txt
      4. Сборку NSIS-установщика с выбором каталога и проверкой целостности
      5. Проверку собранного установщика

    Examples:
      powershell -ExecutionPolicy Bypass -File scripts\build_release.ps1
      powershell -ExecutionPolicy Bypass -File scripts\build_release.ps1 -Version 1.0.0 -NsisDir 'D:\System folders\Documents\ProjectVolna\tools\nsis\nsis-3.10'
#>
param(
    [string]$Version = '1.0.0',
    [string]$NsisDir = 'D:\System folders\Documents\ProjectVolna\tools\nsis\nsis-3.10',
    [string]$TargetDir = 'target_build',
    [switch]$SkipFetchLibmpv,
    [switch]$SkipInstaller
)

$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $Root

# Гарантируем доступность cargo и MinGW, если скрипт запущен из обычного окна
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if ((Test-Path $cargoBin) -and (($env:PATH -split ';') -notcontains $cargoBin)) {
    $env:PATH = "$cargoBin;$env:PATH"
}
$mingwBin = 'D:\System folders\Documents\ProjectVolna\tools\winlibs\mingw64\bin'
if ((Test-Path $mingwBin) -and (($env:PATH -split ';') -notcontains $mingwBin)) {
    $env:PATH = "$mingwBin;$env:PATH"
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Не найден cargo. Установите Rust и добавьте каталог bin в PATH.'
}

$env:CARGO_TARGET_DIR = Join-Path $Root $TargetDir
$releaseDir = Join-Path $Root "$TargetDir\release"
$distDir = Join-Path $Root 'dist'
New-Item -ItemType Directory -Force -Path $distDir | Out-Null

# 1. Шрифты Inter и libmpv-2.dll
if (-not $SkipFetchLibmpv) {
    & (Join-Path $PSScriptRoot 'fetch-fonts.ps1') -FontsDir (Join-Path $Root 'assets\fonts')
    & (Join-Path $PSScriptRoot 'fetch-libmpv.ps1') -RuntimeDir (Join-Path $Root 'runtime')
}

# 2. Сборка приложения (build.rs копирует libmpv-2.dll рядом с volna.exe)
Write-Host "`n=== cargo build --release ==="
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release завершился с ошибкой' }

$exe = Join-Path $releaseDir 'volna.exe'
$dll = Join-Path $releaseDir 'libmpv-2.dll'
foreach ($f in @($exe, $dll)) {
    if (-not (Test-Path $f)) { throw "Отсутствует обязательный артефакт сборки: $f" }
}

$exeSize = (Get-Item $exe).Length
$dllSize = (Get-Item $dll).Length
$exeHash = (Get-FileHash -Algorithm SHA256 $exe).Hash.ToLowerInvariant()
$dllHash = (Get-FileHash -Algorithm SHA256 $dll).Hash.ToLowerInvariant()
Write-Host "volna.exe   $exeSize байт  SHA256=$exeHash"
Write-Host "libmpv-2.dll $dllSize байт  SHA256=$dllHash"

$sums = Join-Path $distDir 'SHA256SUMS.txt'
@(
    "$exeHash  volna.exe",
    "$dllHash  libmpv-2.dll"
) | Set-Content -Path $sums -Encoding utf8

if ($SkipInstaller) { exit 0 }

# 3. Сборка установщика NSIS
$makensis = Join-Path $NsisDir 'makensis.exe'
if (-not (Test-Path $makensis)) { throw "Не найден makensis.exe: $makensis" }

$nsiDir = Join-Path $Root 'installer'
$setupName = "Volna-Setup-$Version-x86_64.exe"
Push-Location $nsiDir
try {
    Write-Host "`n=== Сборка установщика $setupName ==="
    & $makensis `
        "/DVOLNA_VERSION=$Version" `
        "/DVOLNA_SOURCE=$releaseDir" `
        '/DVOLNA_ARCH=x86_64' `
        "/DVOLNA_EXE_SIZE=$exeSize" `
        "/DVOLNA_DLL_SIZE=$dllSize" `
        'Volna.nsi'
    if ($LASTEXITCODE -ne 0) { throw 'makensis завершился с ошибкой' }
} finally {
    Pop-Location
}

$setup = Join-Path $distDir $setupName
if (-not (Test-Path $setup)) { throw "Установщик не был создан: $setup" }
$setupHash = (Get-FileHash -Algorithm SHA256 $setup).Hash.ToLowerInvariant()
Add-Content -Path $sums -Encoding utf8 -Value "$setupHash  $setupName"
Write-Host "`nГотово:"
Write-Host "  $setup ($([math]::Round((Get-Item $setup).Length / 1MB, 1)) МБ)"
Write-Host "  SHA256=$setupHash"
Write-Host "  Контрольные суммы: $sums"
