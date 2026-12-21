@echo off
rem Bam dup file nay de chay thegreenroom-assign (phu de tieng Viet).
rem Ban dong goi: da co san thu vien va model, khong can mang.
rem Them tham so, vi du:  thegreenroom-assign.cmd --song-ngu   hoac   thegreenroom-assign.cmd --tu-kiem-tra
chcp 65001 >nul
cd /d "%~dp0"
set "PYVER="
if exist "libs\PYTHON_VERSION" set /p PYVER=<"libs\PYTHON_VERSION"
where py >nul 2>nul
if errorlevel 1 (
  python thegreenroom_assign.py %*
) else if defined PYVER (
  py -%PYVER% thegreenroom_assign.py %*
) else (
  py -3 thegreenroom_assign.py %*
)
if errorlevel 1 (
  echo.
  echo thegreenroom-assign da dung do loi. Doc thong bao o tren.
  pause
)
