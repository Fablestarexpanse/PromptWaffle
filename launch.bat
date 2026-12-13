@echo off
rem Start PromptWaffle from this folder. Builds it first if it has not been
rem built, and again if the code changed since (after a git pull, say), so
rem the program that starts is always the code in this folder.
cd /d "%~dp0"
set EXE=rust\target\release\promptwaffle.exe
where cargo >nul 2>nul
if errorlevel 1 (
  if exist "%EXE%" goto run
  echo Rust is not installed. Get it from https://rustup.rs and run this again.
  pause
  exit /b 1
)
if not exist "%EXE%" echo First run: building PromptWaffle. This takes a few minutes.
cargo build --release --manifest-path rust\Cargo.toml
if errorlevel 1 (
  echo.
  echo Build failed.
  echo - If PromptWaffle is open, close it and run this again.
  echo - If the messages above mention link.exe or MSVC, install the Visual Studio
  echo   Build Tools with "Desktop development with C++", then run this again.
  echo - If they say a newer Rust is needed, run "rustup update", then run
  echo   this again.
  if exist "%EXE%" goto offer
  pause
  exit /b 1
)
goto run
:offer
rem The program built before is still here: offer it rather than nothing.
echo.
echo PromptWaffle from an earlier build is still here. It does not have the
echo newest changes.
choice /c YN /m "Start the earlier build"
if errorlevel 2 exit /b 1
:run
start "" "%EXE%"
