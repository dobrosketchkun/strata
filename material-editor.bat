@echo off
cd /d "%~dp0"
if exist "Matter Lab.exe" (
    "Matter Lab.exe" --material-editor %*
) else (
    call run.bat --material-editor %*
)
