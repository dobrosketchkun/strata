@echo off
cd /d "%~dp0"
if exist "Expedition.exe" (
    "Expedition.exe" --ability-editor %*
) else (
    call expedition.bat --ability-editor %*
)
