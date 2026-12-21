# Bio-Launcher.ps1 — chạy Bio khi Windows/SmartScreen chặn mở file .exe
#
# Cách dùng: bấm chuột phải vào file này > "Run with PowerShell",
# hoặc dùng Bio.cmd kèm theo.
#
# Vì sao cần: file .exe tải từ Internet bị gắn "Mark of the Web" (Zone.Identifier),
# nên SmartScreen hiện cảnh báo "Windows protected your PC". Script này:
#   1) Gỡ Mark of the Web khỏi bio.exe (Unblock-File) — hợp lệ, do chính người
#      dùng chủ động chạy, không qua mặt cơ chế nào.
#   2) Khởi chạy bio.exe.
# Không cần quyền admin. Không tải gì thêm từ mạng.

$ErrorActionPreference = 'Stop'

# Thư mục chứa script này.
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe  = Join-Path $here 'bio.exe'

if (-not (Test-Path $exe)) {
    Write-Host "Khong tim thay bio.exe canh file nay ($exe)." -ForegroundColor Red
    Write-Host "Hay dat Bio-Launcher.ps1 cung thu muc voi bio.exe." -ForegroundColor Yellow
    Read-Host "Nhan Enter de dong"
    exit 1
}

Write-Host "Dang go 'Mark of the Web' khoi bio.exe..." -ForegroundColor Cyan
try {
    Unblock-File -Path $exe
    Write-Host "Da go. Dang khoi chay Bio..." -ForegroundColor Green
} catch {
    Write-Host "Khong go duoc Mark of the Web: $($_.Exception.Message)" -ForegroundColor Yellow
    Write-Host "Van thu khoi chay..." -ForegroundColor Yellow
}

Start-Process -FilePath $exe
