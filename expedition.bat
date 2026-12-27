@echo off
cd /d "%~dp0"
cargo run --locked --release --bin expedition -- %*
if errorlevel 1 pause
