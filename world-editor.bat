@echo off
cd /d "%~dp0"
if exist "Expedition.exe" (
    "Expedition.exe" --world-editor %*
) else (
    call expedition.bat --world-editor %*
)
