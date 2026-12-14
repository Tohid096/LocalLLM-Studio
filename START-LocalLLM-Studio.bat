@echo off
rem LocalLLM Studio v4.4.0 Tauri launcher.
rem Runs the app from its own folder (portable). If the app exits with an
rem error, shows the tail of the log so you can see why (and copy it into a
rem bug report).
setlocal
cd /d "%~dp0"

if not exist "%~dp0WebView2Loader.dll" (
  echo ============================================================
  echo  WebView2Loader.dll is missing from this folder!
  echo  The app cannot start without it. Keep it next to
  echo  LocalLLM-Studio.exe - both ship in the same zip.
  echo ============================================================
  pause
  exit /b 1
)

echo Starting LocalLLM Studio...
"%~dp0LocalLLM-Studio.exe" %*
set EXITCODE=%ERRORLEVEL%

if not "%EXITCODE%"=="0" (
  echo.
  echo ============================================================
  echo  LocalLLM Studio exited with code %EXITCODE%.
  echo  Last lines of the log ^( full log: logs^\
  echo  next to the app, and %%APPDATA%%\LocalLLM Studio\logs\app.log ^):
  echo ============================================================
  if exist "%~dp0LocalLLM-Studio.log" (
    powershell -NoProfile -Command "Get-Content -LiteralPath '%~dp0LocalLLM-Studio.log' -Tail 40"
  ) else (
    echo  No log file was created next to the exe.
    echo  This usually means something blocked the exe BEFORE it started:
    echo   - Windows Defender / antivirus quarantined it, or
    echo   - the folder is not writable.
    echo  Run Trust-App.ps1 ^( Run with PowerShell ^) and try again.
  )
  echo.
  pause
)
endlocal
