@echo off
rem Install (or update) Prompt2Panel's ComfyUI nodes (the prompt box and the Krea 2 guide).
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
xcopy /e /i /y /q comfyui-node\prompt2panel "%COMFY%\custom_nodes\prompt2panel" >nul
if errorlevel 1 (
  echo Could not copy the nodes to "%COMFY%\custom_nodes\prompt2panel".
  if "%~2"=="" pause
  exit /b 1
)
>comfyui-node\installed-to.txt echo %COMFY%
echo Installed to "%COMFY%\custom_nodes\prompt2panel".
echo Restart ComfyUI.
if "%~2"=="" pause
