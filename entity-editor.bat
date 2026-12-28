@echo off
cd /d "%~dp0"
if exist "Expedition.exe" (
    "Expedition.exe" --entity-editor %*
) else (
    call expedition.bat --entity-editor %*
)
