@echo off
REM ============================================================
REM  ZeroOne Notes (零一便签) - one click release build
REM  Output: src-tauri\target\release\bundle\nsis\*.exe
REM ============================================================
setlocal
cd /d "%~dp0"

echo [1/3] Installing frontend dependencies...
call pnpm install
if errorlevel 1 goto fail

echo.
echo [2/3] Building Tauri bundle (Rust release, this takes a while)...
call pnpm tauri build
if errorlevel 1 goto fail

echo.
echo [3/3] Done. Installer:
echo   src-tauri\target\release\bundle\nsis\
echo.
pause
exit /b 0

:fail
echo.
echo BUILD FAILED. See the output above.
echo Common cause on Windows: missing Visual Studio C++ Build Tools.
echo   Workload required: "Desktop development with C++"
echo.
pause
exit /b 1
