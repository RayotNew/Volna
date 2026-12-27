<#
.SYNOPSIS
    Загружает libmpv-2.dll для Windows (x86_64) из официальных сборок mpv-winbuild-cmake.
.DESCRIPTION
    Ищет последний релиз shinchiro/mpv-winbuild-cmake, скачивает архив mpv-dev-x86_64
    и извлекает из него libmpv-2.dll в каталог runtime/.

    Для распаковки 7z используется установленный 7-Zip, либо официальный
    переносный 7z.exe из 7z2409-x64.exe (устанавливается во временную папку
    без прав администратора). Дополнительных зависимостей не требуется.

    Examples:
      powershell -ExecutionPolicy Bypass -File scripts\fetch-libmpv.ps1
#>
param(
    [string]$RuntimeDir = (Join-Path $PSScriptRoot '..\runtime'),
    [string]$ApiRelease = 'https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest',
    [string]$SevenZipInstaller = 'https://www.7-zip.org/a/7z2409-x64.exe'
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$RuntimeDir = [System.IO.Path]::GetFullPath($RuntimeDir)
New-Item -ItemType Directory -Force -Path $RuntimeDir | Out-Null

$target = Join-Path $RuntimeDir 'libmpv-2.dll'
if (Test-Path $target) {
    Write-Host "libmpv-2.dll уже присутствует: $target"
    exit 0
}

Write-Host 'Запрос последнего релиза mpv-winbuild-cmake...'
$release = Invoke-RestMethod -Uri $ApiRelease -Headers @{ 'User-Agent' = 'volna-build' }
$asset = $release.assets | Where-Object { $_.name -match '^mpv-dev-x86_64-.*\.7z$' } | Select-Object -First 1
if (-not $asset) {
    throw 'В последнем релизе не найден архив mpv-dev-x86_64-*.7z'
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("volna-mpv-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

try {
    Write-Host "Скачивание $($asset.name) ($([math]::Round($asset.size / 1MB, 1)) МБ)..."
    $archive = Join-Path $tmp $asset.name
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $archive -UseBasicParsing

    # Поиск 7z.exe: PATH -> Program Files -> официальный переносный дистрибутив во temp
    $sevenZip = $null
    $cmd = Get-Command 7z -ErrorAction SilentlyContinue
    if ($cmd) { $sevenZip = $cmd.Source }
    if (-not $sevenZip) {
        foreach ($candidate in @('C:\Program Files\7-Zip\7z.exe', 'C:\Program Files (x86)\7-Zip\7z.exe')) {
            if (Test-Path $candidate) { $sevenZip = $candidate; break }
        }
    }
    if (-not $sevenZip) {
        Write-Host 'Установка переносного 7-Zip во временную папку...'
        $installer = Join-Path $tmp '7z-setup.exe'
        $portableDir = Join-Path $tmp '7z'
        Invoke-WebRequest -Uri $SevenZipInstaller -OutFile $installer -UseBasicParsing
        $p = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$portableDir") -Wait -PassThru
        if ($p.ExitCode -ne 0 -or -not (Test-Path (Join-Path $portableDir '7z.exe'))) {
            throw 'Не удалось подготовить переносный 7-Zip для распаковки архива.'
        }
        $sevenZip = Join-Path $portableDir '7z.exe'
    }

    Write-Host 'Извлечение libmpv-2.dll...'
    & $sevenZip x -y "-o$tmp" $archive 'libmpv-2.dll' | Out-Null
    if ($LASTEXITCODE -ne 0) { throw '7-Zip не смог извлечь libmpv-2.dll.' }

    $extracted = Join-Path $tmp 'libmpv-2.dll'
    if (-not (Test-Path $extracted)) {
        throw 'Архив не содержит libmpv-2.dll.'
    }
    Copy-Item $extracted $target -Force
    Write-Host "Готово: $target ($([math]::Round((Get-Item $target).Length / 1MB, 1)) МБ)"
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
