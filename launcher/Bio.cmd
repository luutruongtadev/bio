@echo off
rem Bio.cmd — mo Bio khi file .exe bi Windows chan.
rem Bam doi vao file nay. No goi PowerShell chay Bio-Launcher.ps1 cung thu muc.
rem Khong can quyen admin.

setlocal
set "HERE=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%HERE%Bio-Launcher.ps1"
endlocal
