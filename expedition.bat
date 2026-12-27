@echo off
cd /d "%~dp0"
".venv\Scripts\python.exe" expedition.py %*
if errorlevel 1 pause
