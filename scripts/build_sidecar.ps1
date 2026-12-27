# Build the standalone Python AI engine sidecar binary for Tauri externalBin.
# Output: apps/desktop/src-tauri/binaries/jusyap-engine-<target-triple>[.exe]

param(
  [string]$TargetTriple = "x86_64-pc-windows-msvc"
)

$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
$EngineDir = Join-Path $Root "services\ai-engine"
$SpecFile = Join-Path $EngineDir "jusyap_engine.spec"
$BinariesDir = Join-Path $Root "apps\desktop\src-tauri\binaries"
$WorkDir = Join-Path $env:TEMP "jusyap-pyinstaller-build"
$DistDir = Join-Path $env:TEMP "jusyap-pyinstaller-dist"

if (-not (Get-Command pyinstaller -ErrorAction SilentlyContinue)) {
  throw "pyinstaller not found on PATH. Install it with: python -m pip install pyinstaller"
}

New-Item -ItemType Directory -Force -Path $BinariesDir | Out-Null

Write-Host "Building JusYap sidecar for target '$TargetTriple'..." -ForegroundColor Cyan
pyinstaller --noconfirm --clean `
  --workpath $WorkDir `
  --distpath $DistDir `
  $SpecFile

if ($LASTEXITCODE -ne 0) {
  throw "PyInstaller failed with exit code $LASTEXITCODE"
}

$Ext = if ($TargetTriple -like "*windows*") { ".exe" } else { "" }
$BuiltBinary = Join-Path $DistDir "jusyap-engine$Ext"
$DestBinary = Join-Path $BinariesDir "jusyap-engine-$TargetTriple$Ext"

Copy-Item -Force $BuiltBinary $DestBinary
$SizeMb = [math]::Round((Get-Item $DestBinary).Length / 1MB, 2)
Write-Host "Sidecar ready: $DestBinary ($SizeMb MB)" -ForegroundColor Green
