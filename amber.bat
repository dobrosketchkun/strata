@echo off
cd /d "%~dp0"
if exist "Expedition.exe" (
    "Expedition.exe" --world amber --kit %*
) else (
    call expedition.bat --world amber --kit %*
)
