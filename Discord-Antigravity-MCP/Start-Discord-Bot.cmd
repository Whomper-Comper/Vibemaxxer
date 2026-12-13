@echo off
setlocal
title Discord-Antigravity-MCP Bot

set "BOT_DIR=%~dp0discord-bot"
if not exist "%BOT_DIR%\Cargo.toml" (
    echo [ERROR] Could not find discord-bot\Cargo.toml next to this launcher.
    pause
    exit /b 1
)

if not exist "%BOT_DIR%\.env" (
    echo [SETUP] .env not found. Copying .env.example -^> .env ...
    copy /Y "%BOT_DIR%\.env.example" "%BOT_DIR%\.env" >nul
    echo Please edit "%BOT_DIR%\.env" with your DISCORD_TOKEN and OWNER_DISCORD_IDS, then run again.
    pause
    exit /b 1
)

if not exist "%BOT_DIR%\access-policy.toml" (
    echo [SETUP] access-policy.toml not found. Copying access-policy.example.toml -^> access-policy.toml ...
    copy /Y "%BOT_DIR%\access-policy.example.toml" "%BOT_DIR%\access-policy.toml" >nul
    echo Please edit "%BOT_DIR%\access-policy.toml" with your Discord ID, projects, and GitHub info, then run again.
    pause
    exit /b 1
)

cd /d "%BOT_DIR%"
echo Starting Discord-Antigravity-MCP Bot + Web UI...
echo (Press Ctrl+C to stop)
echo.

if exist "%BOT_DIR%\target\release\discord-antigravity-bot.exe" (
    "%BOT_DIR%\target\release\discord-antigravity-bot.exe"
) else (
    cargo run --release
)

if errorlevel 1 (
    echo.
    echo [ERROR] Bot exited with code %errorlevel%.
    pause
)
