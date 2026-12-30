@echo off
setlocal EnableDelayedExpansion
rem MultiDroid Multi-Instance Manager (launch 1..10+ isolated instances on Windows)
set "EXE=%~dp0multi-droid.exe"
for /f "delims=" %%f in ('dir /b /o:d "%~dp0multi-droid-v*.exe" 2^>nul') do set "EXE=%~dp0%%f"

if not exist "%EXE%" (
    echo multi-droid.exe tidak ditemukan di %~dp0
    pause
    exit /b 1
)

:menu
cls
echo ============================================
echo   MultiDroid - Windows Multi-Instance Manager
echo ============================================
echo   Executable: %EXE%
echo.
echo   [1] Buka instance tertentu (contoh: 1, 2, 10, kerja)
echo   [2] Buka banyak instance sekaligus (contoh: 1 sampai 10)
echo   [3] Buka 1 instance baru otomatis (--new)
echo   [4] Lihat daftar instance dan status (--list)
echo   [5] Keluar
echo.
set /p "CH=Pilih menu [1-5]: "

if "%CH%"=="1" (
    set /p "ID=Masukkan nomor/nama instance (default 1): "
    if "!ID!"=="" set "ID=1"
    start "" "%EXE%" --instance "!ID!"
    goto menu
)
if "%CH%"=="2" (
    set /p "COUNT=Jumlah instance yang ingin dibuka (1-16, contoh 10): "
    for /l %%i in (1,1,!COUNT!) do (
        echo Membuka MultiDroid #%%i ...
        start "" "%EXE%" --instance %%i
        timeout /t 1 /nobreak >nul
    )
    goto menu
)
if "%CH%"=="3" (
    start "" "%EXE%" --new
    goto menu
)
if "%CH%"=="4" (
    echo.
    "%EXE%" --list
    echo.
    pause
    goto menu
)
if "%CH%"=="5" exit /b 0
goto menu
