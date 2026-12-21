@echo off
rem Bam dup file nay de chay Bio (phu de tieng Viet).
rem Ban dong goi: da co san thu vien va model, khong can mang.
rem Them tham so, vi du:  Chay-Bio.cmd --song-ngu   hoac   Chay-Bio.cmd --tu-kiem-tra
chcp 65001 >nul
cd /d "%~dp0"
set "PYVER="
if exist "libs\PYTHON_VERSION" set /p PYVER=<"libs\PYTHON_VERSION"
where py >nul 2>nul
if errorlevel 1 (
  python bio_dich.py %*
) else if defined PYVER (
  py -%PYVER% bio_dich.py %*
) else (
  py -3 bio_dich.py %*
)
if errorlevel 1 (
  echo.
  echo Bio da dung do loi. Doc thong bao o tren.
  pause
)
