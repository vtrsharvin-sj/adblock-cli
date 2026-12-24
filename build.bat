@echo off
setlocal

echo ============================================================
echo  AdBlock CLI - Release Build
echo ============================================================

:: Check for Rust
where rustup >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Rust is not installed.
    echo   Install it from: https://rustup.rs/
    pause
    exit /b 1
)

:: Ensure GNU toolchain is installed
echo [1/4] Checking Rust GNU toolchain...
rustup toolchain install stable-x86_64-pc-windows-gnu --no-self-update >nul 2>&1
rustup target add x86_64-pc-windows-gnu >nul 2>&1

:: Check for MinGW GCC — install via winget if missing
where gcc >nul 2>&1
if errorlevel 1 (
    echo [2/4] Installing MinGW-w64 GCC via winget...
    winget install --id BrechtSanders.WinLibs.POSIX.UCRT -e --accept-package-agreements --accept-source-agreements
    if errorlevel 1 (
        echo [ERROR] Could not install MinGW. Install manually from https://winlibs.com/
        pause
        exit /b 1
    )
    :: Reload PATH
    for /f "tokens=*" %%i in ('where gcc 2^>nul') do set GCC_PATH=%%i
) else (
    echo [2/4] GCC found.
)

:: Find MinGW bin path and add to PATH for this session
for /f "tokens=*" %%i in ('where gcc 2^>nul') do (
    for %%j in ("%%i") do set "MINGW_BIN=%%~dpj"
    goto :found_gcc
)
:found_gcc

echo [3/4] Building release binary...
set PATH=%MINGW_BIN%;%PATH%
cargo +stable-x86_64-pc-windows-gnu build --release --offline

if errorlevel 1 (
    echo.
    echo [ERROR] Build failed. Try running: cargo fetch
    echo   Then run build.bat again.
    pause
    exit /b 1
)

echo.
echo [4/4] Done!
echo.
echo   Output: target\x86_64-pc-windows-gnu\release\adblock.exe
echo.
echo   Copy adblock.exe anywhere and run as Administrator:
echo     adblock enable    - enable ad blocking
echo     adblock disable   - disable ad blocking
echo     adblock update    - refresh blocklists
echo     adblock status    - show status
echo.
pause
