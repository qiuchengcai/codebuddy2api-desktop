# CodeBuddy2API Desktop 构建脚本
# 产出：便携版目录 desktop/release/CodeBuddy2API/
#   ├── CodeBuddy2API.exe      (Tauri 外壳)
#   └── backend/
#       └── codebuddy2api-backend.exe  (PyInstaller 后端)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$desktop = Join-Path $root 'desktop'

Write-Host "==> [1/3] 构建后端 exe (PyInstaller)" -ForegroundColor Cyan
Set-Location $root
& "$root\venv\Scripts\pyinstaller.exe" --clean --noconfirm "$desktop\codebuddy2api-backend.spec"
if ($LASTEXITCODE -ne 0) { throw 'PyInstaller 构建失败' }

Write-Host "==> [2/3] 构建 Tauri 外壳 (release)" -ForegroundColor Cyan
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:APPDATA\npm;$env:Path"
Set-Location "$desktop\src-tauri"
cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'cargo build 失败' }

Write-Host "==> [3/3] 组装便携版" -ForegroundColor Cyan
$release = Join-Path $desktop 'release\CodeBuddy2API'
$backendDir = Join-Path $release 'backend'
New-Item -ItemType Directory -Force -Path $backendDir | Out-Null
Copy-Item "$desktop\src-tauri\target\release\codebuddy2api-desktop.exe" (Join-Path $release 'CodeBuddy2API.exe') -Force
Copy-Item "$root\dist\codebuddy2api-backend.exe" (Join-Path $backendDir 'codebuddy2api-backend.exe') -Force

# GNU 工具链运行时依赖（缺任一 DLL 应用无法启动：0xC0000135）
Copy-Item "$desktop\src-tauri\target\release\WebView2Loader.dll" (Join-Path $release 'WebView2Loader.dll') -Force -ErrorAction SilentlyContinue
Copy-Item "$env:USERPROFILE\.cargo\bin\libgcc_s_seh-1.dll" (Join-Path $release 'libgcc_s_seh-1.dll') -Force -ErrorAction SilentlyContinue
Copy-Item "$env:USERPROFILE\.cargo\bin\libwinpthread-1.dll" (Join-Path $release 'libwinpthread-1.dll') -Force -ErrorAction SilentlyContinue
if (-not (Test-Path (Join-Path $release 'WebView2Loader.dll'))) {
    throw '缺少 WebView2Loader.dll，请先成功构建 release'
}

Write-Host "完成：$release" -ForegroundColor Green
Write-Host "  CodeBuddy2API.exe" -ForegroundColor Green
Write-Host "  WebView2Loader.dll / libgcc_s_seh-1.dll / libwinpthread-1.dll" -ForegroundColor Green
Write-Host "  backend\codebuddy2api-backend.exe" -ForegroundColor Green
