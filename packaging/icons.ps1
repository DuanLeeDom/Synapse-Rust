# Regenerates every derived Synapse app icon from assets/app-icon/synapse-original.png.
# Mirrors the FilmCraft/Craft convention (assets/app-icon/ + hicolor/), using ImageMagick
# so it works on Windows, Linux and macOS.
#
#   pwsh packaging/icons.ps1      (or: powershell -File packaging/icons.ps1)
param()

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dir = Join-Path $root 'assets\app-icon'
$src = Join-Path $dir 'synapse-original.png'
$appId = 'com.duanlee.synapse'
$date = (Get-Date).ToString('yyyy-MM-dd')

if (-not (Test-Path -LiteralPath $src)) { throw "Arte original não encontrada: $src" }
if (-not (Get-Command magick -ErrorAction SilentlyContinue)) { throw 'ImageMagick (magick) é necessário' }

function Write-Attribution {
  param([string]$Arquivo, [string]$Titulo, [string]$Notas)
  $texto = @(
    "asset:        $Arquivo"
    'title:        Synapse app icon — ' + $Titulo
    'author:       Duan Lee (Synapse owner)'
    'source:       original work, assets/app-icon/synapse-original.png'
    'license:      MIT (see assets/app-icon/LICENSE.txt)'
    "added:        $date for Duan Lee"
    "notes:        $Notas"
  ) -join "`n"
  $destino = Join-Path $dir "$Arquivo.attribution"
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $destino) | Out-Null
  Set-Content -LiteralPath $destino -Value $texto -Encoding utf8
}

# Renders derived PNGs
& magick $src -resize 1024x1024 (Join-Path $dir 'synapse-1024.png')
& magick $src -resize 256x256 (Join-Path $dir 'synapse.png')

# macOS Dock/runtime: Apple's grid puts the tile body at 824/1024 with transparent margin.
# For a 512 px output: 512 * 824 / 1024 = 412 px tile, 50 px margin each side.
& magick (Join-Path $dir 'synapse-1024.png') -resize 412x412 -background none -gravity center -extent 512x512 (Join-Path $dir 'synapse-macos-512.png')

# Linux hicolor icon theme
foreach ($s in @(16, 24, 32, 48, 64, 128, 256, 512)) {
  $targetDir = Join-Path $dir "hicolor\${s}x${s}\apps"
  New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
  & magick $src -resize "${s}x${s}" (Join-Path $targetDir "$appId.png")
}

# Scalable hicolor entry: SVG wrapper embedding the 512 px PNG (the master is raster, not a vector trace)
$png512 = Join-Path $dir 'hicolor\512x512\apps\com.duanlee.synapse.png'
$b64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes($png512))
$scalableDir = Join-Path $dir 'hicolor\scalable\apps'
New-Item -ItemType Directory -Force -Path $scalableDir | Out-Null
$svg = "<svg xmlns=`"http://www.w3.org/2000/svg`" viewBox=`"0 0 512 512`" width=`"512`" height=`"512`">`n  <image width=`"512`" height=`"512`" href=`"data:image/png;base64,$b64`"/>`n</svg>`n"
Set-Content -LiteralPath (Join-Path $scalableDir "$appId.svg") -Value $svg -Encoding utf8

# Windows .ico (16-256 px), embedded in synapse.exe by crates/synapse-app/build.rs
& magick $src -define 'icon:auto-resize=256,128,64,48,40,32,24,20,16' (Join-Path $dir 'synapse.ico')

# Attribution sidecars (Craft convention: one per derived asset)
Write-Attribution 'synapse-1024.png' '1024 px render' 'Rendered from synapse-original.png at 1024x1024 via ImageMagick.'
Write-Attribution 'synapse.png' '256 px runtime icon' 'Embedded in synapse.exe via include_bytes! and eframe ViewportBuilder::with_icon.'
Write-Attribution 'synapse-macos-512.png' 'macOS Dock icon (Apple grid)' 'Tile body 412 px inside a 512 px transparent canvas (824/1024 Apple grid).'
Write-Attribution 'synapse.ico' 'Windows .ico (16-256 px)' 'Packed with magick -define icon:auto-resize; embedded in synapse.exe by crates/synapse-app/build.rs.'
Write-Attribution "hicolor/$appId.png" 'Linux hicolor theme (16-512 px)' 'Full-bleed tile under hicolor/<size>/apps/'
Write-Attribution "hicolor/scalable/$appId.svg" 'Linux hicolor scalable entry' 'SVG wrapper embedding the 512 px PNG; master artwork is raster, not a vector trace.'

Write-Output 'Icons written to assets/app-icon/'
