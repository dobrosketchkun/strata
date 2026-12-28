@echo off
cd /d "%~dp0"
if exist "Expedition.exe" (
    "Expedition.exe" --studio %*
) else (
    call expedition.bat --studio %*
)
