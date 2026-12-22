@echo off
cd /d "%~dp0"
if not exist ".venv\Scripts\python.exe" (
  python -m venv .venv || goto failed
)
.venv\Scripts\python.exe -c "import fastapi,uvicorn,onnxruntime,ytmusicapi,yt_dlp,yt_dlp_ejs" 2>nul || (
  .venv\Scripts\python.exe -m pip install -r requirements.txt || goto failed
)
if not exist dist\index.html (
  call npm ci || goto failed
  call npm run build || goto failed
)
.venv\Scripts\python.exe launch.py
if errorlevel 1 goto failed
exit /b
:failed
echo Stillwave could not start. Check the dependencies in README.md.
pause
