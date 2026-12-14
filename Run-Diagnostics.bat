@echo off
rem LocalLLM Studio v4.4.0 diagnostics (works even if the app never starts).
rem Collects hardware info, WebView2 status and the app logs into diag.txt.
setlocal
cd /d "%~dp0"
set DIAG=%~dp0diag.txt

echo Collecting diagnostics (no app window)...

> "%DIAG%" echo ============================================================
>> "%DIAG%" echo  LocalLLM Studio v4.4.0 diagnostics - %DATE% %TIME%
>> "%DIAG%" echo ============================================================

>> "%DIAG%" echo.
>> "%DIAG%" echo --- SYSTEM ---
systeminfo >> "%DIAG%" 2>&1

>> "%DIAG%" echo.
>> "%DIAG%" echo --- GPU (video controllers) ---
powershell -NoProfile -Command "Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, AdapterRAM | Format-List" >> "%DIAG%" 2>&1

>> "%DIAG%" echo.
>> "%DIAG%" echo --- WebView2 runtime (must be Installed or higher) ---
reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A3961A03}\pv" >> "%DIAG%" 2>&1
reg query "HKCU\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A3961A03}\pv" >> "%DIAG%" 2>&1

>> "%DIAG%" echo.
>> "%DIAG%" echo --- ENGINES ---
>> "%DIAG%" echo llama-server: >> "%DIAG%"
if exist "%~dp0engines\llama\llama-server.exe" (>> "%DIAG%" echo   FOUND) else (>> "%DIAG%" echo   MISSING - run scripts\get-engines.ps1)
>> "%DIAG%" echo sd-server: >> "%DIAG%"
if exist "%~dp0engines\sd\sd-server.exe" (>> "%DIAG%" echo   FOUND) else (>> "%DIAG%" echo   MISSING - run scripts\get-engines.ps1)

>> "%DIAG%" echo.
>> "%DIAG%" echo --- APP LOG (next to exe, last 60 lines) ---
if exist "%~dp0LocalLLM-Studio.log" (
  powershell -NoProfile -Command "Get-Content -LiteralPath '%~dp0LocalLLM-Studio.log' -Tail 60" >> "%DIAG%" 2>&1
) else (
  >> "%DIAG%" echo  no log next to the exe - the app never started ^(antivirus block^?^) or it is the very first run
)

>> "%DIAG%" echo --- WebView2Loader.dll (must sit next to the exe) ---
if exist "%~dp0WebView2Loader.dll" (>> "%DIAG%" echo   FOUND) else (>> "%DIAG%" echo   MISSING - this is why the app will not start!)

>> "%DIAG%" echo.
>> "%DIAG%" echo --- APP LOG (%%APPDATA%%\LocalLLM Studio\logs\app.log, last 60 lines) ---
if exist "%APPDATA%\LocalLLM Studio\logs\app.log" (
  powershell -NoProfile -Command "Get-Content -LiteralPath '%APPDATA%\LocalLLM Studio\logs\app.log' -Tail 60" >> "%DIAG%" 2>&1
) else if exist "%APPDATA%\localllm-studio\logs\app.log" (
  powershell -NoProfile -Command "Get-Content -LiteralPath '%APPDATA%\localllm-studio\logs\app.log' -Tail 60" >> "%DIAG%" 2>&1
) else (
  >> "%DIAG%" echo  no %%APPDATA%% log - the app never reached startup logging
)

echo.
echo ======================= diag.txt =======================
type "%DIAG%"
echo ========================================================
echo.
echo Files to attach when reporting problems:
echo   %DIAG%
echo   %%APPDATA%%\LocalLLM Studio\logs\app.log
echo.
pause
endlocal
