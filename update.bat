@echo off
rem Update PromptWaffle: get the newest code for this branch and rebuild.
rem Close PromptWaffle first: Windows cannot replace the exe while it runs.
cd /d "%~dp0"
git pull --ff-only
if errorlevel 1 (
  echo Could not get the newest code. Nothing was rebuilt.
  pause
  exit /b 1
)
cargo build --release --manifest-path rust\Cargo.toml
if errorlevel 1 (
  echo Build failed. If PromptWaffle is open, close it and run this again.
  pause
  exit /b 1
)
rem The ComfyUI node, if it was installed from here, is brought up to date.
if exist comfyui-node\installed-to.txt call "%~dp0install-comfyui-node.bat" "" quiet
echo Updated. Start it with launch.bat.
pause
