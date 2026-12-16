@echo off
setlocal EnableExtensions
chcp 65001 >nul

set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
set "APP_DIR=%LOCALAPPDATA%\Programs\DuyHaiAIMonitor"
set "RELEASE_DIR=%ROOT%\rust\target\release"

set "UI_ONLY=0"
set "NO_LAUNCH=0"
set "NO_PAUSE=0"
set "HELP=0"
set "UNKNOWN_ARG="
set "EXIT_CODE=0"

:parse_args
if "%~1"=="" goto args_parsed
if /I "%~1"=="--ui-only" (
    set "UI_ONLY=1"
    shift
    goto parse_args
)
if /I "%~1"=="--no-launch" (
    set "NO_LAUNCH=1"
    shift
    goto parse_args
)
if /I "%~1"=="--no-pause" (
    set "NO_PAUSE=1"
    shift
    goto parse_args
)
if /I "%~1"=="--help" (
    set "HELP=1"
    shift
    goto parse_args
)
if /I "%~1"=="-h" (
    set "HELP=1"
    shift
    goto parse_args
)

if not defined UNKNOWN_ARG set "UNKNOWN_ARG=%~1"
shift
goto parse_args

:args_parsed
if defined UNKNOWN_ARG (
    echo [LOI] Khong ho tro tham so: %UNKNOWN_ARG%
    echo.
    set "EXIT_CODE=2"
    call :print_usage
    goto finish
)
if "%HELP%"=="1" (
    call :print_usage
    goto finish
)
echo ========================================================================
echo  DH 17.03 - Cap nhat nhanh tu ma nguon (khong dong goi bo cai .exe)
echo ========================================================================
echo  Thu muc ma nguon : %ROOT%
echo  Thu muc cai dat  : %APP_DIR%
if "%UI_ONLY%"=="1" (
    echo  Che do           : Chi dong bo giao dien/data ^(--ui-only^)
) else (
    echo  Che do           : Bien dich Rust Release + dong bo giao dien/data
)
echo.

net session >nul 2>&1
if not errorlevel 1 (
    echo [LOI] Khong chay UPDATE_DH1703.cmd bang quyen Administrator.
    echo       Hay chay bang tai khoan Windows thuong de tranh loi quyen thu muc va khoi dong app.
    set "EXIT_CODE=1"
    goto finish
)

if not exist "%APP_DIR%\DuyHaiAIMonitor.exe" (
    echo [LOI] Khong tim thay "%APP_DIR%\DuyHaiAIMonitor.exe".
    echo       Vui long cai dat DH 17.03 vao thu muc mac dinh truoc khi chay script cap nhat.
    set "EXIT_CODE=1"
    goto finish
)

if "%UI_ONLY%"=="1" goto skip_build
where cargo.exe >nul 2>&1
if errorlevel 1 (
    echo [LOI] Khong tim thay cargo.exe tren PATH.
    echo       Hay cai Rust toolchain hoac chay voi --ui-only neu chi cap nhat giao dien/data.
    set "EXIT_CODE=1"
    goto finish
)

set "LIBRE_PANEL_HOME="
set "LIBRE_PANEL_DATA="
set "CARGO_TARGET_DIR="

echo [1/5] Dang bien dich Rust Release ^(co the mat vai chuc giay^)...
pushd "%ROOT%\rust" >nul
if errorlevel 1 (
    echo [LOI] Khong the truy cap thu muc "%ROOT%\rust".
    set "EXIT_CODE=1"
    goto finish
)
cargo build --locked --release -p libre-panel -p libre-panel-desktop --bins
set "BUILD_RC=%ERRORLEVEL%"
popd >nul
if not "%BUILD_RC%"=="0" (
    echo [LOI] Bien dich Rust that bai ^(ma loi %BUILD_RC%^). App dang chay van duoc giu nguyen.
    set "EXIT_CODE=%BUILD_RC%"
    goto finish
)

for %%F in (DuyHaiAIMonitor.exe libre-panel.exe libre-panel-window.exe libre-panel-tray.exe) do (
    if not exist "%RELEASE_DIR%\%%F" (
        echo [LOI] Thieu file sau khi bien dich: "%RELEASE_DIR%\%%F"
        set "EXIT_CODE=1"
        goto finish
    )
)
goto stop_app

:skip_build
echo [1/5] Bo qua buoc bien dich Rust ^(--ui-only^).

:stop_app
echo [2/5] Dang dung cac tien trinh DH 17.03 dang chay...
for %%P in (DuyHaiAIMonitor.exe libre-panel.exe LibrePanel.exe libre-panel-window.exe libre-panel-tray.exe) do (
    taskkill /IM "%%P" /F >nul 2>&1
)
ping -n 2 127.0.0.1 >nul

if "%UI_ONLY%"=="1" goto skip_copy_bins
echo [3/5] Dang cap nhat 4 file .exe vao thu muc cai dat...
for %%F in (DuyHaiAIMonitor.exe libre-panel.exe libre-panel-window.exe libre-panel-tray.exe) do (
    copy /Y "%RELEASE_DIR%\%%F" "%APP_DIR%\%%F" >nul
    if errorlevel 1 (
        echo [LOI] Khong the ghi de "%APP_DIR%\%%F". Hay dam bao app da thoat han.
        set "EXIT_CODE=1"
        goto finish
    )
)
goto sync_data

:skip_copy_bins
echo [3/5] Giu nguyen cac file .exe hien tai ^(--ui-only^).

:sync_data
echo [4/5] Dang dong bo du lieu giao dien ^& theme ^(data -^> share\libre-panel^)...
robocopy "%ROOT%\data" "%APP_DIR%\share\libre-panel" /E /NFL /NDL /NJH /NJS /NC /NS /NP /XD .git __pycache__ >nul
set "ROBO_RC=%ERRORLEVEL%"
if %ROBO_RC% GEQ 8 (
    echo [LOI] Dong bo du lieu that bai ^(robocopy code %ROBO_RC%^).
    set "EXIT_CODE=1"
    goto finish
)

if not exist "%APP_DIR%\scripts" mkdir "%APP_DIR%\scripts" >nul 2>&1
for %%S in (SETUP_AGY_SLOTS.ps1 REMOVE_AGY_SLOTS.ps1) do (
    if exist "%ROOT%\packaging\dh1703\scripts\%%S" (
        copy /Y "%ROOT%\packaging\dh1703\scripts\%%S" "%APP_DIR%\scripts\%%S" >nul
        if errorlevel 1 (
            echo [LOI] Khong the sao chep script "%%S" vao "%APP_DIR%\scripts\".
            set "EXIT_CODE=1"
            goto finish
        )
    )
)

if "%NO_LAUNCH%"=="0" (
    echo [5/5] Dang khoi dong lai DH 17.03...
    start "" /D "%APP_DIR%" "%APP_DIR%\DuyHaiAIMonitor.exe"
) else (
    echo [5/5] Bo qua khoi dong lai ^(--no-launch^).
)

echo.
echo [THANH CONG] Da cap nhat xong DH 17.03 vao "%APP_DIR%".
goto finish

:print_usage
echo Cach dung:
echo   UPDATE_DH1703.cmd [--ui-only] [--no-launch] [--no-pause] [--help]
echo.
echo Tuy chon:
echo   --ui-only    Chi dong bo thu muc data/ va scripts/, khong bien dich lai Rust
echo   --no-launch  Khong tu khoi dong lai DuyHaiAIMonitor.exe sau khi cap nhat
echo   --no-pause   Khong dung man hinh pause o cuoi script
echo   --help, -h   Hien thi huong dan su dung
exit /b 0

:finish
echo.
if "%NO_PAUSE%"=="0" pause
exit /b %EXIT_CODE%
