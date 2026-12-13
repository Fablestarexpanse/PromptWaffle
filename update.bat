@echo off
rem Update PromptWaffle: get the newest code for this branch and rebuild.
rem Close PromptWaffle first: Windows cannot replace the exe while it runs.
cd /d "%~dp0"
where git >nul 2>nul
if errorlevel 1 (
  echo Git is not installed. Get it from https://git-scm.com and run this again.
  pause
  exit /b 1
)
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust is not installed. Get it from https://rustup.rs and run this again.
  pause
  exit /b 1
)
git pull --ff-only
if errorlevel 1 (
  echo.
  echo Could not get the newest code. Nothing was changed or rebuilt.
  echo - No internet, or GitHub did not answer: try again later.
  echo - If git says the update cannot be fast-forwarded or that local changes
  echo   would be overwritten, this folder has changes of its own. They were
  echo   left alone. Run "git status" here to see them.
  pause
  exit /b 1
)
cargo build --release --manifest-path rust\Cargo.toml
if errorlevel 1 (
  echo.
  echo Build failed.
  echo - If PromptWaffle is open, close it and run this again.
  echo - If the messages above mention link.exe or MSVC, install the Visual Studio
  echo   Build Tools with "Desktop development with C++", then run this again.
  echo - If they say a newer Rust is needed, run "rustup update", then run
  echo   this again.
  pause
  exit /b 1
)
rem The ComfyUI node, if it was installed from here, is brought up to date.
if exist comfyui-node\installed-to.txt call "%~dp0install-comfyui-node.bat" "" quiet
echo Updated. Start it with launch.bat.
pause
