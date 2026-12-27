<#
.SYNOPSIS
    Загружает шрифты Inter (4 начертания + лицензию) в assets/fonts/.
.DESCRIPTION
    Используется при сборке из исходников: TTF-файлы не хранятся в Git,
    а встраиваются в бинарник через include_bytes! в src/theme.rs.

    Examples:
      powershell -ExecutionPolicy Bypass -File scripts\fetch-fonts.ps1
#>
param(
    [string]$FontsDir = (Join-Path $PSScriptRoot '..\assets\fonts'),
    [string]$FontsUrl = 'https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip'
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$FontsDir = [System.IO.Path]::GetFullPath($FontsDir)
New-Item -ItemType Directory -Force -Path $FontsDir | Out-Null

$names = @('Inter-Regular.ttf', 'Inter-Medium.ttf', 'Inter-SemiBold.ttf', 'Inter-Bold.ttf')
if (($names | Where-Object { -not (Test-Path (Join-Path $FontsDir $_)) }).Count -eq 0) {
    Write-Host 'Шрифты Inter уже присутствуют в assets/fonts.'
    exit 0
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("volna-fonts-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$zip = Join-Path $tmp 'Inter-4.1.zip'
try {
    Write-Host 'Скачивание Inter 4.1...'
    Invoke-WebRequest -Uri $FontsUrl -OutFile $zip -UseBasicParsing
    Write-Host 'Распаковка...'
    Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp 'out') -Force
    foreach ($name in $names) {
        $src = Join-Path $tmp "out\extras\ttf\$name"
        if (-not (Test-Path $src)) { throw "В архиве Inter не найден файл extras/ttf/$name" }
        Copy-Item $src (Join-Path $FontsDir $name) -Force
        Write-Host "  $name"
    }
    $lic = Join-Path $tmp 'out\LICENSE.txt'
    if (Test-Path $lic) { Copy-Item $lic (Join-Path $FontsDir 'Inter-LICENSE.txt') -Force }
    Write-Host 'Готово.'
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
