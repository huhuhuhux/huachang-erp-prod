# 华畅医疗器械经营 GSP/ERP 自研系统 — 全量回归验收脚本 (Windows PowerShell 5.1 兼容)
param(
    [switch]$SkipTests
)

$ErrorActionPreference = "Continue"

$RootDir = Split-Path -Parent $PSScriptRoot
$BackendDir = Join-Path $RootDir "backend"
$FrontendDir = Join-Path $RootDir "frontend"

$CargoBin = "C:\Users\Administrator\.cargo\bin"
$W64Bin = "D:\tool\w64devkit\bin"
$NodeBin = "C:\Users\Administrator\AppData\Local\Programs\nodejs"

$extraParts = @()
if (Test-Path $CargoBin) { $extraParts += $CargoBin }
if (Test-Path $W64Bin) { $extraParts += $W64Bin }
if (Test-Path $NodeBin) { $extraParts += $NodeBin }
if ($extraParts.Count -gt 0) {
    $env:Path = ($extraParts -join ";") + ";" + $env:Path
}

$checkOk = $false
$testOk = $false
$buildOk = $false

Write-Host "=====================================================" -ForegroundColor Cyan
Write-Host "  1/3 后端静态检查: cargo check --all-targets" -ForegroundColor Cyan
Write-Host "=====================================================" -ForegroundColor Cyan
Push-Location $BackendDir
cargo check --all-targets
if ($LASTEXITCODE -eq 0) {
    $checkOk = $true
    Write-Host "[PASS] cargo check --all-targets" -ForegroundColor Green
} else {
    Write-Host "[FAIL] cargo check --all-targets (exit=$LASTEXITCODE)" -ForegroundColor Red
}

Write-Host "`n=====================================================" -ForegroundColor Cyan
Write-Host "  2/3 后端集成与单元回归: cargo test" -ForegroundColor Cyan
Write-Host "=====================================================" -ForegroundColor Cyan
if ($SkipTests) {
    Write-Host "[SKIP] 已按参数跳过 cargo test" -ForegroundColor Yellow
    $testOk = $true
} else {
    cargo test
    if ($LASTEXITCODE -eq 0) {
        $testOk = $true
        Write-Host "[PASS] cargo test" -ForegroundColor Green
    } else {
        Write-Host "[FAIL] cargo test (exit=$LASTEXITCODE)" -ForegroundColor Red
    }
}
Pop-Location

Write-Host "`n=====================================================" -ForegroundColor Cyan
Write-Host "  3/3 前端生产构建: npm.cmd run build" -ForegroundColor Cyan
Write-Host "=====================================================" -ForegroundColor Cyan
Push-Location $FrontendDir
npm.cmd run build
if ($LASTEXITCODE -eq 0) {
    $buildOk = $true
    Write-Host "[PASS] npm.cmd run build" -ForegroundColor Green
} else {
    Write-Host "[FAIL] npm.cmd run build (exit=$LASTEXITCODE)" -ForegroundColor Red
}
Pop-Location

Write-Host "`n=====================================================" -ForegroundColor Cyan
Write-Host "  前端 dist/assets 分包体积清单 (按大小降序)" -ForegroundColor Cyan
Write-Host "=====================================================" -ForegroundColor Cyan
$AssetsDir = Join-Path $FrontendDir "dist\assets"
if (Test-Path $AssetsDir) {
    $files = Get-ChildItem -Path $AssetsDir -File | Sort-Object Length -Descending
    $totalBytes = 0
    foreach ($f in $files) {
        $kb = [math]::Round($f.Length / 1024.0, 2)
        $totalBytes += $f.Length
        Write-Host ("  {0,-42} {1,8:N2} kB" -f $f.Name, $kb)
    }
    $totalKb = [math]::Round($totalBytes / 1024.0, 2)
    Write-Host ("  ----------------------------------------------------")
    Write-Host ("  合计 ({0} 个文件)                          {1,8:N2} kB" -f $files.Count, $totalKb) -ForegroundColor Cyan
} else {
    Write-Host "  未找到 dist/assets 目录" -ForegroundColor Yellow
}

Write-Host "`n=====================================================" -ForegroundColor Cyan
Write-Host "  全量回归汇总" -ForegroundColor Cyan
Write-Host "=====================================================" -ForegroundColor Cyan
if ($checkOk) { Write-Host "  cargo check --all-targets : PASS" -ForegroundColor Green } else { Write-Host "  cargo check --all-targets : FAIL" -ForegroundColor Red }
if ($testOk)  { Write-Host "  cargo test                : PASS" -ForegroundColor Green } else { Write-Host "  cargo test                : FAIL" -ForegroundColor Red }
if ($buildOk) { Write-Host "  npm.cmd run build         : PASS" -ForegroundColor Green } else { Write-Host "  npm.cmd run build         : FAIL" -ForegroundColor Red }

if ($checkOk -and $testOk -and $buildOk) {
    Write-Host "`n结果: ALL GREEN" -ForegroundColor Green
    exit 0
} else {
    Write-Host "`n结果: FAILED" -ForegroundColor Red
    exit 1
}
