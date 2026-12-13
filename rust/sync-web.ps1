# Đồng bộ mã nguồn web Lừa Chill vào rust/www trước khi đóng gói release (Windows)
$ErrorActionPreference = 'Stop'
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$webRoot = Split-Path -Parent $scriptDir
$outDir = Join-Path $scriptDir 'www'

if (Test-Path $outDir) {
  Remove-Item -Recurse -Force $outDir
}
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

foreach ($f in @('index.html', 'config.js', 'pwa.webmanifest', 'sw.js')) {
  $src = Join-Path $webRoot $f
  if (Test-Path $src) {
    Copy-Item $src (Join-Path $outDir $f) -Force
  }
}

foreach ($d in @('assets', 'core', 'module-suc-khoe', 'module-tycoon-tamly')) {
  $src = Join-Path $webRoot $d
  if (Test-Path $src) {
    Copy-Item $src (Join-Path $outDir $d) -Recurse -Force
  }
}

Write-Output "Synced Lừa Chill web assets into $outDir"
