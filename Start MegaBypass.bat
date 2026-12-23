@echo off
title MegaBypass by Yasaiek
cd /d "%~dp0"

if not exist "MegaBypass.pyw" goto noapp

set "PYW="
where pythonw >nul 2>nul && set "PYW=pythonw"
if not defined PYW where pyw >nul 2>nul && set "PYW=pyw"
if not defined PYW goto nopython

start "" "%PYW%" "%~dp0MegaBypass.pyw" %*
exit /b 0

:noapp
echo Nie widze pliku MegaBypass.pyw w tym folderze.
pause
exit /b 1

:nopython
echo Nie znalazlem Pythona - pythonw.exe. Zainstaluj Pythona z python.org i sprobuj ponownie.
pause
exit /b 1
