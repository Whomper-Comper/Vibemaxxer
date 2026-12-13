# Vibemaxxer

A modular quality-of-life toolkit for AI-assisted development with **Antigravity**, **ANT (`antjs.org`)**, **Rust**, and **Discord**. Designed for fast workflows, low token usage, hard safety guardrails, and zero-glow pure-black native tooling.

---

## Repository Structure

```text
Vibemaxxer/
├── README.md                                 # Overview & quick start (this file)
├── AGENTS.md                                 # Monorepo rules & verified commands for AI agents
├── Agent-Instructions/                       # 1. Global Antigravity rules, skills, hooks & sync
│   ├── rules/AGENTS.md                       # 16 universal agent rules (synced to ~/.gemini/AGENTS.md)
│   ├── skills/                               # 7 progressive-disclosure skills (~30 tokens idle each)
│   ├── hooks/                                # Zero-token PreToolUse guard + long-work Stop pinger
│   └── scripts/                              # sync.mjs (ANT) & sync.ps1 (PowerShell)
├── Discord-Antigravity-MCP/                  # 2. Discord bot, GitHub feed, Web UI/Activity & MCP
│   ├── discord-bot/                          # Rust bot (serenity + axum + rusqlite + rust-embed)
│   ├── mcp/                                  # ANT TypeScript stdio MCP server + per-user installer
│   ├── Start-Discord-Bot.cmd                 # One-click bot launcher
│   └── Create-Desktop-Shortcut.cmd           # Creates a Windows Desktop shortcut
└── utils/                                    # 3. Standalone & unified developer utilities
    ├── antigravity-launcher/                 # Pure-Rust native project launcher GUI & sync CLI
    │   ├── src/bin/antigravity-library.rs    # Unified sleek pure-black egui GUI (LIBRARY | BOT PANEL)
    │   └── src/bin/antigravity-sync.rs       # Non-destructive manifest scanner & validator CLI
    └── local-bot-control-panel/              # Dual-mode Windows Local + Oracle SSH Discord Bot Panel
        ├── src/lib.rs                        # Embeddable crate (used by antigravity-launcher)
        └── src/bin/local-bot-panel.rs        # Standalone native Windows desktop app
```

---

## Prerequisites

- **Windows 10/11** (PowerShell 5.1+ / CMD)
- **[ANT JavaScript/TypeScript Runtime](https://antjs.org/)** (`ant` installed at `%USERPROFILE%\.ant\bin\ant.exe` and on `PATH`)
- **[Rust Toolchain](https://rustup.rs/)** (`rustc` + `cargo`, edition `2024`, `x86_64-pc-windows-msvc`)
- **[Mozilla Firefox](https://www.mozilla.org/firefox/)** *(default browser preference for UI previews and launcher links)*

---

## 1. Global Agent Instructions, Skills & Hooks (`Agent-Instructions/`)

Source-of-truth configuration deployed into `%USERPROFILE%\.gemini\`. See [Agent-Instructions/README.md](./Agent-Instructions/README.md).

- **16 Universal Rules (`rules/AGENTS.md`)**:
  - Short, plain, token-saving chat replies by default — while keeping implementation plans, docs, handoffs, and `Delete-Request` blocks technically detailed.
  - Hard boundaries on GitHub pushes (local commits allowed, post-push clean worktree removal) and EXE/installer builds (`ant compile`, PyInstaller, Nuitka, etc.).
  - ANT runtime default for JS/TS, Firefox default browser, Rule 15 sleek square pure-black zero-glow UI default, Rule 8 session handoffs with 3-tier cleanup + `Delete-Request`, Rule 14 session-scoped Discord MCP, and Rule 16 project library sync.
- **7 Progressive-Disclosure Skills (`skills/`)**:
  - `ant-js` (+ full verified CLI/API reference)
  - `antigravity-library` (project library manifest & `antigravity-sync` conventions)
  - `bug-hunt` (structured local audit playbook for `"optimize and bughunt"`)
  - `docs-sync` (pre-push documentation + post-push clean worktree checklist)
  - `project-bootstrap` (clean repo scaffold for ANT JS/TS or Python)
  - `session-handoff` (`HANDOFF.md` + safe temp cleanup + explained `Delete-Request`)
  - `windows-exe-release` (explicit-request-only EXE build & SHA-256 smoke-test checklist)
- **Zero-Token Lifecycle Hooks (`hooks/`)**:
  - `safety-guard.mjs` (`PreToolUse` on `run_command|write_file|edit_file`): hard-**denies** agent edits to `access-policy.toml` or `discord-bot/.env`, and forces confirmation (`force_ask`) on `git push`, destructive Git resets/cleans/force worktree removals, and EXE build tools.
  - `long-work-ping.mjs` (`PreInvocation` + `Stop`): tracks turn elapsed time and pings you in Discord automatically when work exceeds the configured threshold (default `120s`), failing silently if the bot is offline.

### Deploy to `~/.gemini/`

```powershell
cd Agent-Instructions
ant .\scripts\sync.mjs --dry-run
ant .\scripts\sync.mjs
```

---

## 2. Discord Bot, MCP Server & Activity UI (`Discord-Antigravity-MCP/`)

Remote-control your Antigravity projects from Discord with strict policy isolation, delegated guest quotas, GitHub commit alerts, and a `gem_harness`-style embedded dark Web UI / Discord Activity. See [Discord-Antigravity-MCP/README.md](./Discord-Antigravity-MCP/README.md) and [Discord-Antigravity-MCP/mcp/README.md](./Discord-Antigravity-MCP/mcp/README.md).

- **Immutable Access Policy (`access-policy.toml`)**: You declare allowed projects, `context_file` paths, allowed chats, GitHub settings, and guest ceilings; Antigravity is mechanically blocked from editing it.
- **Interaction Model**:
  - **Slash commands (`/`)** for setup, browsing, and administration: `/projects`, `/chats`, `/profile`, `/grant`, `/revoke`, `/usage`, `/github`, `/activity`, `/status`.
  - **`@Bot` pings** for direct prompting in the bound project/chat (`@Bot fix the parser bug`) or quick browsing (`@Bot`, `@Bot projects`, `@Bot chats`, `@Bot switch <project>`, `@Bot stop`, `@Bot status`).
- **Session-Scoped MCP**: Regular local chats do not call `discord-antigravity`. Only sessions launched from Discord (carrying `[Discord Session Context]`) load the project's `context_file` and report back via MCP.
- **Embedded Dark Web UI & Discord Activity**: Served directly from the Rust binary via `rust-embed` (`http://127.0.0.1:3141/?token=...` in Firefox, or inside Discord Activities via OAuth2).

### Quick Start

```powershell
cd Discord-Antigravity-MCP\discord-bot
Copy-Item .env.example .env
Copy-Item access-policy.example.toml access-policy.toml
# Edit .env (DISCORD_TOKEN, OWNER_DISCORD_IDS) and access-policy.toml (projects, GitHub)

# Start easily from the repo root (or run Create-Desktop-Shortcut.cmd once)
cd ..
.\Start-Discord-Bot.cmd

# Install the ANT MCP server into ~/.gemini/config/mcp_config.json
cd mcp
ant .\install.mjs --profile default --token <YOUR_PROFILE_MCP_TOKEN>
```

---

## 3. Utilities (`utils/`)

### `utils/antigravity-launcher/` — Antigravity Library (Standalone or Unified UI)

Pure-Rust native project library launcher and manifest sync CLI for unified Antigravity project folders (`%USERPROFILE%\Downloads\Antigravity`). See [utils/antigravity-launcher/README.md](./utils/antigravity-launcher/README.md).

- **`antigravity-library` (GUI)**: Native `egui`/`eframe` desktop app styled with the Rule 15 sleek square pure-black theme (zero glow), unified **`LIBRARY | BOT PANEL`** top-bar switcher (can also be built decoupled via `--no-default-features`), grouped project sidebar, search & filters (`All`, `Running`, `Pinned`, `Archive`), one-click Play/Stop/Restart, Windows Job Object process-tree cleanup, live stdout/stderr console, Firefox URL opening, and ~1s hot-reload of `library.json`.
- **`antigravity-sync` (CLI)**: Non-destructive folder scanner (`sync`, `sync --prune`, `sync --dry-run`), schema validator (`validate`), project lister (`list --json`), and launch profile editor (`set-profile`).

### `utils/local-bot-control-panel/` — Local Bot Control Panel (Windows Local + Oracle VM SSH)

Pure-Rust dual-mode Discord bot control panel that runs either **standalone** (`local-bot-panel.exe`) or embedded inside **Antigravity Library**. See [utils/local-bot-control-panel/README.md](./utils/local-bot-control-panel/README.md).

- **Local Windows Mode**: Manages local Discord bots natively on Windows with Job Object process-tree cleanup, runtime auto-detect (`ant`, `pnpm`, `npm`, `python`, `cargo`), Git pull/reset/status, dependency install/build/slash-command sync, redacted `.env` inspection, local DB backups, and live log streaming.
- **Oracle Cloud VM Mode (SSH/PM2)**: Full Windows OpenSSH (`ssh`/`scp`/`tar`/`icacls`) parity with ARM64/x64 setup checks, 2 GiB swap prep, managed `ecosystem.config.cjs`, 30s PM2 status polling, live log following, and safe 3-mode removal.
- **Dual-Mode File Explorer & Imports**: Inline file browser/editor for both local Windows folders and remote Linux VMs, plus one-click import from `library.json` and legacy `OracleDiscordBotControlPanel` `config.json`.

### Build & Use

```powershell
# Build standalone Local Bot Control Panel
cd utils\local-bot-control-panel
cargo test
cargo build --release
.\target\release\local-bot-panel.exe

# Build unified Antigravity Library (LIBRARY | BOT PANEL) + sync CLI
cd ..\antigravity-launcher
cargo test
cargo build --release

# Scan %USERPROFILE%\Downloads\Antigravity and sync library.json
.\target\release\antigravity-sync.exe sync
.\target\release\antigravity-sync.exe validate

# Launch unified GUI (or open straight into Bot Panel view)
.\target\release\antigravity-library.exe
.\target\release\antigravity-library.exe --view bots
```

---

## Privacy & Security Hygiene

- No personal usernames, real paths, emails, Discord IDs, or API tokens are tracked in this repository.
- Secrets (`.env`) and live access policies (`access-policy.toml`) are gitignored and protected from agent modification by `safety-guard.mjs`.
- Local bridges bind strictly to `127.0.0.1`; MCP tokens are stored only as SHA-256 hashes in SQLite.
