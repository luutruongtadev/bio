@echo off
rem Bam dup file nay de chay Bio (phu de tieng Viet).
rem Lan dau se tu cai thu vien va tai model (~220 MB), can mang mot lan.
chcp 65001 >nul
cd /d "%~dp0"
py -3 bio_dich.py %*
if errorlevel 1 (
  echo.
  echo Bio da dung do loi. Doc thong bao o tren.
  pause
)
