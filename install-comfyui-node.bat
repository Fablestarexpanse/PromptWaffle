@echo off
rem Install (or update) the PromptWaffle Prompt node in ComfyUI.
rem Give the ComfyUI folder (the one that holds custom_nodes), or run it
rem with no folder and type it when asked. update.bat repeats the copy.
setlocal
cd /d "%~dp0"
set "COMFY=%~1"
if "%COMFY%"=="" if exist comfyui-node\installed-to.txt set /p COMFY=<comfyui-node\installed-to.txt
if "%COMFY%"=="" set /p "COMFY=ComfyUI folder (the one that holds custom_nodes): "
set "COMFY=%COMFY:"=%"
if not exist "%COMFY%\custom_nodes\" (
  echo No custom_nodes folder in "%COMFY%". Nothing was installed.
  if "%~2"=="" pause
  exit /b 1
)
xcopy /e /i /y /q comfyui-node\promptwaffle "%COMFY%\custom_nodes\promptwaffle" >nul
if errorlevel 1 (
  echo Could not copy the node to "%COMFY%\custom_nodes\promptwaffle".
  if "%~2"=="" pause
  exit /b 1
)
rem The Krea 2 Guide and Depth nodes went with the Comic view.
if exist "%COMFY%\custom_nodes\promptwaffle\krea2_guide.py" del "%COMFY%\custom_nodes\promptwaffle\krea2_guide.py"
>comfyui-node\installed-to.txt echo %COMFY%
echo Installed to "%COMFY%\custom_nodes\promptwaffle".
echo Restart ComfyUI, then add the node: PromptWaffle ^> PromptWaffle Prompt.
if "%~2"=="" pause
