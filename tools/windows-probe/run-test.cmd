@echo off
setlocal
cd /d "%~dp0"
echo Studio Tool Relay - discovery-only test
echo.
echo Before continuing, open an empty Baseplate in Roblox Studio and enable
echo Studio as MCP server in Assistant's Manage MCP Servers settings.
echo This test discovers tools. It does not execute tools or change your place.
echo.
pause
"%~dp0studio-discovery-probe.exe" > "%~dp0studio-probe.yaml" 2> "%~dp0studio-probe-errors.txt"
set "probe_exit=%errorlevel%"
echo.
if "%probe_exit%"=="0" (
  echo Discovery succeeded. Review studio-probe.yaml before sharing it.
) else (
  echo Discovery failed with exit code %probe_exit%.
  echo Error details:
  type "%~dp0studio-probe-errors.txt"
)
echo.
echo Results are saved beside this launcher:
echo   studio-probe.yaml
echo   studio-probe-errors.txt
echo.
echo Send both files back after reviewing them for private information.
pause
exit /b %probe_exit%
