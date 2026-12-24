@echo off
setlocal

set "INSTALL_DIR=%LOCALAPPDATA%\Programs\AdBlock"

if not exist "%~dp0adblock.exe" (
    echo [ERROR] adblock.exe must be in the same folder as install.bat.
    echo Download both files from the Releases page and run install.bat again.
    pause
    exit /b 1
)

if not exist "%INSTALL_DIR%" mkdir "%INSTALL_DIR%"
if errorlevel 1 (
    echo [ERROR] Could not create "%INSTALL_DIR%".
    pause
    exit /b 1
)

copy /y "%~dp0adblock.exe" "%INSTALL_DIR%\adblock.exe" >nul
if errorlevel 1 (
    echo [ERROR] Could not copy adblock.exe to "%INSTALL_DIR%".
    pause
    exit /b 1
)

powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference = 'Stop'; $installDir = Join-Path $env:LOCALAPPDATA 'Programs\AdBlock'; $userPath = [Environment]::GetEnvironmentVariable('Path', 'User'); $entries = @($userPath -split ';' | Where-Object { $_ }); if (-not ($entries | Where-Object { $_.TrimEnd('\') -ieq $installDir.TrimEnd('\') })) { [Environment]::SetEnvironmentVariable('Path', (($entries + $installDir) -join ';'), 'User') }"
if errorlevel 1 (
    echo [ERROR] Could not add the installation folder to your user PATH.
    pause
    exit /b 1
)

echo.
echo AdBlock CLI installed to "%INSTALL_DIR%".
echo Open a new Command Prompt, then run: adblock enable
echo Approve the Windows Administrator prompt when it appears.
echo You can now run adblock from any folder.
pause
