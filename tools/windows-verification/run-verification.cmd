@echo off
setlocal
cd /d "%~dp0"
echo Studio Tool Relay - guided Phase 0 verification
echo Extract this entire ZIP before running. Administrator access is not needed.
echo.
"%~dp0studio-verification.exe" 2> "%~dp0verification-errors.txt"
set "probe_exit=%errorlevel%"
echo.
if not "%probe_exit%"=="0" (
  echo Verification stopped with exit code %probe_exit%.
  type "%~dp0verification-errors.txt"
)
echo Review verification-errors.txt and the report in the new results folder.
echo Do not send private-* files or screenshots unless you choose to share them.
echo.
pause
exit /b %probe_exit%
