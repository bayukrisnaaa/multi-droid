@echo off
rem Tries out all parts of MultiDroid on this computer; the result is in storage\check.txt
rem It takes the newest multi-droid-v....exe in this folder
set "P=%~dp0multi-droid.exe"
for /f "delims=" %%f in ('dir /b /o:d "%~dp0multi-droid-v*.exe" 2^>nul') do set "P=%~dp0%%f"
start "" "%P%" --check %*
