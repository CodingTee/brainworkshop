@echo off
python "%~dp0build_exe.py" build_exe
exit /b %ERRORLEVEL%
