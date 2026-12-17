@echo off
setlocal
cd /d "%~dp0" || exit /b 1
cargo build --locked --release --target-dir target || exit /b 1
echo Built target\release\origins-desk.exe
