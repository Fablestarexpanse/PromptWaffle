@echo off
rem Start PromptWaffle from this folder. Builds it first if it has not been built.
cd /d "%~dp0"
set EXE=rust\target\release\promptwaffle.exe
if exist "%EXE%" goto run
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust is not installed. Get it from https://rustup.rs and run this again.
  pause
  exit /b 1
)
echo First run: building PromptWaffle. This takes a few minutes.
cargo build --release --manifest-path rust\Cargo.toml
if errorlevel 1 (
  echo Build failed.
  pause
  exit /b 1
)
:run
start "" "%EXE%"
