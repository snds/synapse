@echo off
REM wsx — Windows launcher for this workspace's own copy of the CLI.
REM Usage:  wsx doctor   ·   wsx health   ·   wsx upgrade   ·   wsx emit all
setlocal
where py >nul 2>nul && (py -3 "%~dp0wsx.py" %* & exit /b %errorlevel%)
where python >nul 2>nul && (python "%~dp0wsx.py" %* & exit /b %errorlevel%)
where python3 >nul 2>nul && (python3 "%~dp0wsx.py" %* & exit /b %errorlevel%)
echo Python was not found. Install it from https://www.python.org/downloads/
echo and tick "Add Python to PATH", then run this again.
exit /b 1
