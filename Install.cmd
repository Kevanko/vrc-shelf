@echo off
setlocal
cd /d "%~dp0"
where py.exe >nul 2>nul
if errorlevel 1 (
  python.exe -I -B scripts\install.py
) else (
  py.exe -3.14 -I -B scripts\install.py
)
if errorlevel 1 (
 echo Installation did not finish. See README.md.
 pause
 exit /b 1
)
start "" "%~dp0outputs\VRC Shelf.exe"
