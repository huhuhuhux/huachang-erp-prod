# 华畅医疗器械经营 GSP/ERP 自研系统 — 一键检查与启动脚本 (Windows PowerShell 5.1 兼容)
param(
    [switch]$NoOpenBrowser,
    [switch]$CheckOnly
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
$BackendDir = Join-Path $RootDir "backend"
$FrontendDir = Join-Path $RootDir "frontend"

$CargoBin = "C:\Users\Administrator\.cargo\bin"
$W64Bin = "D:\tool\w64devkit\bin"
$NodeBin = "C:\Users\Administrator\AppData\Local\Programs\nodejs"

function Build-DevPath {
    $parts = @()
    if (Test-Path $CargoBin) { $parts += $CargoBin }
    if (Test-Path $W64Bin) { $parts += $W64Bin }
    if (Test-Path $NodeBin) { $parts += $NodeBin }
    return ($parts -join ";")
}

$ExtraPath = Build-DevPath
if ($ExtraPath -ne "") {
    $env:Path = "$ExtraPath;$env:Path"
}

Write-Host "=====================================================" -ForegroundColor Cyan
Write-Host "  华畅医疗器械经营 GSP/ERP 自研系统 — 一键启动检查" -ForegroundColor Cyan
Write-Host "=====================================================" -ForegroundColor Cyan

if (Get-Command rustc -ErrorAction SilentlyContinue) {
    Write-Host "Rust : $(rustc --version)" -ForegroundColor Green
} else {
    Write-Host "Rust : 未检测到 rustc，请确认已安装至 $CargoBin" -ForegroundColor Red
    exit 1
}

if (Get-Command node -ErrorAction SilentlyContinue) {
    Write-Host "Node : $(node --version)" -ForegroundColor Green
} else {
    Write-Host "Node : 未检测到 node，请确认已安装至 $NodeBin" -ForegroundColor Red
    exit 1
}

function Test-PortOpen {
    param([int]$Port)
    try {
        $client = New-Object System.Net.Sockets.TcpClient
        $async = $client.BeginConnect("127.0.0.1", $Port, $null, $null)
        $ok = $async.AsyncWaitHandle.WaitOne(800, $false)
        if ($ok -and $client.Connected) {
            $client.Close()
            return $true
        }
        $client.Close()
        return $false
    } catch {
        return $false
    }
}

$PgBat = "D:\tool\pgsql\start_pgsql.bat"
$RedisBat = "D:\tool\redis\start.bat"

$pgOk = Test-PortOpen -Port 5432
if (-not $pgOk) {
    Write-Host "PostgreSQL (127.0.0.1:5432): 未启动" -ForegroundColor Yellow
    if ((-not $CheckOnly) -and (Test-Path $PgBat)) {
        Write-Host "  正在尝试启动: $PgBat" -ForegroundColor Cyan
        Start-Process -FilePath "cmd.exe" -ArgumentList "/c `"$PgBat`"" -WorkingDirectory (Split-Path -Parent $PgBat)
        Start-Sleep -Seconds 3
        $pgOk = Test-PortOpen -Port 5432
    }
}

$redisOk = Test-PortOpen -Port 6379
if (-not $redisOk) {
    Write-Host "Redis      (127.0.0.1:6379): 未启动" -ForegroundColor Yellow
    if ((-not $CheckOnly) -and (Test-Path $RedisBat)) {
        Write-Host "  正在尝试启动: $RedisBat" -ForegroundColor Cyan
        Start-Process -FilePath "cmd.exe" -ArgumentList "/c `"$RedisBat`"" -WorkingDirectory (Split-Path -Parent $RedisBat)
        Start-Sleep -Seconds 2
        $redisOk = Test-PortOpen -Port 6379
    }
}

if ($pgOk) {
    Write-Host "PostgreSQL (127.0.0.1:5432): OK" -ForegroundColor Green
} else {
    Write-Host "PostgreSQL (127.0.0.1:5432): FAIL (请手动运行 $PgBat)" -ForegroundColor Red
}

if ($redisOk) {
    Write-Host "Redis      (127.0.0.1:6379): OK" -ForegroundColor Green
} else {
    Write-Host "Redis      (127.0.0.1:6379): FAIL (请手动运行 $RedisBat)" -ForegroundColor Red
}

if (-not $pgOk -or -not $redisOk) {
    Write-Host "`n基础服务未全部就绪，请先确认 PostgreSQL 与 Redis 已启动。" -ForegroundColor Red
    exit 1
}

if ($CheckOnly) {
    Write-Host "`n环境检查通过（-CheckOnly 模式，未启动前后端进程）。" -ForegroundColor Green
    exit 0
}

Write-Host "`n正在打开独立窗口启动后端与前端服务..." -ForegroundColor Cyan

$BackendCmd = "`$env:Path = '$ExtraPath;' + `$env:Path; Set-Location '$BackendDir'; Write-Host '=== 华畅 ERP 后端 (Axum :8080) ===' -ForegroundColor Cyan; cargo run"
$FrontendCmd = "`$env:Path = '$ExtraPath;' + `$env:Path; Set-Location '$FrontendDir'; Write-Host '=== 华畅 ERP 前端 (Vite :5173) ===' -ForegroundColor Cyan; npm.cmd run dev"

Start-Process -FilePath "powershell.exe" -ArgumentList "-NoExit", "-ExecutionPolicy", "Bypass", "-Command", $BackendCmd
Start-Process -FilePath "powershell.exe" -ArgumentList "-NoExit", "-ExecutionPolicy", "Bypass", "-Command", $FrontendCmd

Write-Host "`n访问地址:" -ForegroundColor Green
Write-Host "  前端界面 : http://127.0.0.1:5173"
Write-Host "  后端健康 : http://127.0.0.1:8080/api/health"
Write-Host "`n默认演示账号:" -ForegroundColor Green
Write-Host "  超级管理员 : admin / admin123"
Write-Host "  在册员工   : 0011 ~ 0019 / 123456"
Write-Host "  演示提示   : 登录页可切换「正式账套 (prod)」与「演示账套 (demo)」"

if (-not $NoOpenBrowser) {
    Start-Sleep -Seconds 2
    Start-Process "http://127.0.0.1:5173"
}
