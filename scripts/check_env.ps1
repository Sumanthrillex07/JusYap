# Check local toolchain readiness for JusYap development.

Write-Host "=== JusYap Environment Check ===" -ForegroundColor Cyan

$tools = @(
  @{ Name = "node"; Required = "Phase 0+" },
  @{ Name = "npm"; Required = "Phase 0+" },
  @{ Name = "python"; Required = "Phase 0+" },
  @{ Name = "uv"; Required = "Recommended" },
  @{ Name = "pyinstaller"; Required = "Phase 1+" },
  @{ Name = "git"; Required = "Phase 0+" },
  @{ Name = "gh"; Required = "GitHub automation" },
  @{ Name = "rustc"; Required = "Phase 1+ (Tauri)" },
  @{ Name = "cargo"; Required = "Phase 1+ (Tauri)" },
  @{ Name = "rustup"; Required = "Phase 1+ (Tauri)" }
)

foreach ($t in $tools) {
  $cmd = Get-Command $t.Name -ErrorAction SilentlyContinue
  if ($cmd) {
    Write-Host "[OK]      $($t.Name.PadRight(14)) $($cmd.Source)" -ForegroundColor Green
  } else {
    Write-Host "[MISSING] $($t.Name.PadRight(14)) (needed for $($t.Required))" -ForegroundColor Yellow
  }
}

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
  Write-Host "[OK]      VS Build Tools found" -ForegroundColor Green
} else {
  Write-Host "[MISSING] VS Build Tools (needed for Windows MSVC Rust linking)" -ForegroundColor Yellow
}

$wv2 = Get-ItemProperty "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue
if ($wv2) {
  Write-Host "[OK]      WebView2       $($wv2.pv)" -ForegroundColor Green
} else {
  Write-Host "[MISSING] WebView2 Runtime" -ForegroundColor Yellow
}
