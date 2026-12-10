@echo off
REM ============================================================
REM  ZeroOne Notes (零一便签) - start development mode with hot reload
REM ============================================================
setlocal
cd /d "%~dp0"

echo Starting ZeroOne Notes in development mode...
echo Close this window to stop.
echo.

call pnpm tauri dev
if errorlevel 1 goto fail
exit /b 0

:fail
echo.
echo DEV START FAILED. See the output above.
echo Common cause on Windows: missing Visual Studio C++ Build Tools.
echo   Workload required: "Desktop development with C++"
echo.
pause
exit /b 1
