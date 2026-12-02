@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"
:menu
cls
echo // Линия
echo.
echo 1. Запустить приложение
echo 2. Собрать готовый portable
echo 3. Собрать установщик MSI
echo 0. Выход
echo.
choice /c 1230 /n /m "Выберите действие: "
if errorlevel 4 exit /b 0
if errorlevel 3 goto msi
if errorlevel 2 goto build
if errorlevel 1 goto run
:run
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0tasks.ps1" -Action Run
goto done
:build
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0tasks.ps1" -Action Build
goto done
:msi
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0tasks.ps1" -Action Msi
:done
echo.
if errorlevel 1 echo Операция не завершена. Подробности выше.
pause
goto menu
