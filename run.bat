@echo off
cd /d "%~dp0"
cargo run --locked --release --bin main -- %*
if errorlevel 1 pause
