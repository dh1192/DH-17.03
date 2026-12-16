@echo off
setlocal
chcp 65001 >nul
cd /d "%~dp0"

set "SCRIPT=DH_AI_Accounts.py"
set "MODE_ARG="
if /I "%~1"=="accounts" (
    shift
    goto find_py
)
if /I "%~1"=="worker" (
    set "SCRIPT=AGY_MULTI.py"
    set "MODE_ARG=--worker"
    shift
    goto find_py
)
if /I "%~1"=="repair" (
    set "SCRIPT=AGY_MULTI.py"
    set "MODE_ARG=--repair"
    shift
    goto find_py
)

:find_py
where py.exe >nul 2>&1
if errorlevel 1 goto fallback
py -3 -c "import sys; raise SystemExit(0 if sys.version_info >= (3,10) else 1)" >nul 2>&1
if errorlevel 1 goto fallback
py -3 -X utf8 "%~dp0%SCRIPT%" %MODE_ARG% %*
goto done

:fallback
where python.exe >nul 2>&1
if errorlevel 1 goto missing
python -c "import sys; raise SystemExit(0 if sys.version_info >= (3,10) else 1)" >nul 2>&1
if errorlevel 1 goto missing
python -X utf8 "%~dp0%SCRIPT%" %MODE_ARG% %*
goto done

:missing
echo Python 3.10+ is required. Install Python from python.org, then retry.
pause
exit /b 1

:done
set "TOOL_RC=%ERRORLEVEL%"
if not "%TOOL_RC%"=="0" pause
exit /b %TOOL_RC%
