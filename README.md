# Vibemaxxer

A modular quality-of-life toolkit for AI-assisted development with **Antigravity**, **Claude Code**, **ANT (`antjs.org`)** and **Rust**. Designed for fast workflows, low token overhead, hard safety guardrails, and zero-glow pure-black native tooling. Antigravity and Claude Code share the same rules, skills, hooks, playbooks, tools and projects folder.

- **For AI agents using Vibemaxxer**: [docs/USING-VIBEMAXXER.md](./docs/USING-VIBEMAXXER.md)
- **For AI agents & maintainers modifying Vibemaxxer**: [docs/TOOLKIT-GUIDE.md](./docs/TOOLKIT-GUIDE.md)

---

## Repository Structure

```text
Vibemaxxer/
├── .gitignore
├── .env.example                              # Template for local gitignored .env (keys, SSH key paths, local dirs)
├── README.md                                 # Overview & quick start (this file)
├── AGENTS.md                                 # Compact workspace agent instructions
├── CLAUDE.md                                 # Claude Code entry point (imports AGENTS.md)
├── t3.json                                   # T3 Code actions for the tools
├── docs/
│   ├── USING-VIBEMAXXER.md                   # Operational CLI & workflow manual for agent users
│   └── TOOLKIT-GUIDE.md                      # Architecture & extension guide for maintainers
├── Agent-Instructions/                       # 1. Rules, skills, hooks & scripts for every agent
│   ├── rules/AGENTS.md                       # 16 universal agent rules
│   ├── skills/                               # 11 progressive-disclosure skills (10 stable + 1 WIP, ~35–45 tokens idle each)
│   ├── hooks/                                # Zero-token PreToolUse guard + long-work Stop pinger
│   ├── tests/                                # Automated ANT tests (hooks, sync, finish_push, installer)
│   └── scripts/                              # sync.mjs (all agents), vibemaxxer.mjs, finish-push.mjs + finish-push/
├── actions/                                  # 2. Copy-paste prompts & plan-first action playbooks
│   ├── README.md                             # Action catalog, invocation guide & template
│   ├── unify-project-library.md              # Project unification, .venv/MCP/path repair & prompts
│   ├── organize-project.md                   # Single-project layout, docs & Delete-Request cleanup
│   ├── clean-computer-and-agents.md          # Windows/dev caches, Rust targets & old agent data
│   └── duplicate-and-tidiness-audit.md       # Read-only Czkawka duplicate, empty & .bak audit
├── claude/                                   # Claude Code adapter (hook adapter, overlay, tests)
├── scripts/
│   └── install-tools.mjs                     # Installer — deploys CLI EXEs + command shims to User PATH
├── Discord-Antigravity-MCP/                  # 3. Discord bot & MCP server (deprecated)
│   ├── discord-bot/                          # Rust bot (serenity + axum + rusqlite + rust-embed)
│   ├── mcp/                                  # ANT TypeScript stdio MCP server + per-user installer
│   ├── Start-Discord-Bot.cmd                 # One-click bot launcher
│   └── Create-Desktop-Shortcut.cmd           # Creates a Windows Desktop shortcut
└── utils/                                    # 4. One Cargo workspace: 4 agent CLIs + 3 native GUIs
    ├── tesla/                                # Tesla — multi-stack test runner, hygiene & log compactor
    ├── radiant/                              # Radiant — repo map, Git diff, multi-repo watch & handoff trail
    ├── pharos/                               # Pharos — read-only .env diff, sync-status, doctor & token audit
    ├── magnetar/                             # Magnetar — disk/~/.gemini cleaner, ports & file locks
    ├── project-library/                      # Project launcher GUI (LIBRARY | BOT PANEL) & project-sync CLI
    ├── toolkit-core/                         # Code shared by every tool (projects folder, paths, processes)
    ├── gui-theme/                            # Look shared by the three desktop apps
    ├── czkawka-lite/                         # MIT Czkawka duplicate/empty/.bak GUI + read-only agent CLI
    └── local-bot-control-panel/              # Dual-mode Windows Local + Oracle SSH Discord bot panel
└── website/                                  # 5. vx.numb.dev ANT docs site & CI deploy workflow
```

---

## Prerequisites

- **Windows 10/11** (PowerShell 5.1+ / CMD)
- **[ANT JavaScript/TypeScript Runtime](https://antjs.org/)** (`ant` installed at `%USERPROFILE%\.ant\bin\ant.exe` and on `PATH`)
- **[Rust Toolchain](https://rustup.rs/)** (`rustc` + `cargo`, edition `2024`, `x86_64-pc-windows-msvc`)
- **[Mozilla Firefox](https://www.mozilla.org/firefox/)** *(default browser preference for UI previews and launcher links)*

---

## 1. Global Agent Instructions, Skills & Hooks (`Agent-Instructions/`)

Source of truth for every coding agent. Hooks, scripts and playbooks install once to `%USERPROFILE%\.vibemaxxer\`; rules and skills go to `%USERPROFILE%\.gemini\` (Antigravity) and `%USERPROFILE%\.claude\` (Claude Code). See [Agent-Instructions/README.md](./Agent-Instructions/README.md).

- **16 Universal Rules (`rules/AGENTS.md`)**: Token-optimized (~9.6 KB, well under the 24 KB cap) covering short plain chat replies vs. detailed plans/docs/handoffs, Rule 2 GitHub push + `"work is finished"` ship flow, Rule 3 EXE build gate, ANT JS/TS default, Firefox default, Rule 8 handoffs + `Delete-Request`, Rule 14 Discord pings, Rule 15 pure-black zero-glow UI & clean product copy (no meta-leaks), and Rule 16 library sync.
- **11 Progressive-Disclosure Skills (`skills/`)**: `ant-js`, `project-library`, `bug-hunt`, `disk-cleanup`, `docs-sync`, `project-bootstrap`, `project-organizer`, `session-handoff`, `ssh-remote-ops` *(WIP)*, `universal-test`, `windows-exe-release`.
- **Zero-Token Lifecycle Hooks (`hooks/`)**:
  - `safety-guard.mjs` (`PreToolUse`): hard-denies edits to `access-policy.toml` or `discord-bot/.env`, and forces confirmation (`force_ask`) on `git push`, `finish-push push`, `install-tools --build`, destructive Git ops, and EXE builders.
  - `long-work-ping.mjs` (`PreInvocation` + `Stop`): sends a [Discord ping](#discord-pings) when a long turn ends.

### Install for your agents

```powershell
ant .\Agent-Instructions\scripts\sync.mjs --dry-run         # preview
ant .\Agent-Instructions\scripts\sync.mjs                   # every agent found
ant .\Agent-Instructions\scripts\sync.mjs --agent claude    # or antigravity, or all
```

Only files that differ are written, each after a backup. Once the tools are installed, `vibemaxxer sync` does the same from any folder and `vibemaxxer status` checks the whole setup. Claude Code details: [claude/README.md](./claude/README.md).

---

## 2. Reusable Agent Actions (`actions/`)

Plan-first copy-paste playbooks installed to `%USERPROFILE%\.vibemaxxer\actions\`, triggered automatically via skills and as `/vm-…` commands in Claude Code. See [actions/README.md](./actions/README.md).

- **`unify-project-library.md`**: Discover scattered projects, group into `%USERPROFILE%\Downloads\Projects\<group>\`, repair `.venv`/MCP config/paths, and sync `library.json`.
- **`organize-project.md`**: Single-project minimal-churn reorganization (`git mv`, docs/`.gitignore`, 3-tier `Delete-Request`).
- **`clean-computer-and-agents.md`**: Tiered Windows/dev caches, surgical Rust `target/` cleanup (preserving release `.exe`s), and old agent data.
- **`duplicate-and-tidiness-audit.md`**: Strictly read-only BLAKE3 duplicate, empty folder/file, and `.bak` audit via `czkawka-lite-cli`.

---

## 3. Discord Bot & MCP Server (`Discord-Antigravity-MCP/`) — deprecated

Runs Antigravity projects from Discord. The code stays and still works, but it gets no new work and the default checks skip it. Setup and tests: [Discord-Antigravity-MCP/README.md](./Discord-Antigravity-MCP/README.md). To be told when an agent finishes, use [Discord pings](#discord-pings) instead.

---

## 4. Utilities (`utils/`)

### Core Agent CLIs (4 Merged Crates)

- **`utils/tesla/` — Tesla** ([README](./utils/tesla/README.md)): Universal multi-stack test runner, static hygiene scanner, and log compactor (`tesla run|detect|hygiene|init|roll|log-stats`). Auto-compacts failing test tails (ANSI strip, `[×N]` dedup, external stack-frame folding), kills hung trees via Windows Job Objects, and blocks Rule 3 EXE builders.
- **`utils/radiant/` — Radiant** ([README](./utils/radiant/README.md)): Repo intelligence & handoff CLI (`radiant map|diff|watch|trail`). Budget-capped `.gitignore`-aware repo map & public symbols, compact Git diff summary, `rayon`-parallel multi-repo sentinel, and Rule 8 handoff generator with live ports (via `magnetar`) and Tier A/B triage.
- **`utils/pharos/` — Pharos** ([README](./utils/pharos/README.md)): 100% read-only diagnostics CLI (`pharos env|sync-status|doctor|tokens`). Secret-safe `.env` key diff, sync check for each agent, toolchain/Git-email/MCP/`.venv` doctor, and prompt token auditor for Antigravity and Claude Code.
- **`utils/magnetar/` — Magnetar** ([README](./utils/magnetar/README.md)): Windows ops CLI (`magnetar audit|clean|locks|ports list|check|kill`). Parallel junction-safe surgical build/cache/`~/.gemini` cleaner (verifying surviving `target/release/*.exe`s) and native Win32 listening-port watcher & safe process-tree killer. `magnetar locks <path>` names the programs that hold a file or folder open.

### Native Pure-Black Desktop GUIs & Companion CLIs (3 Crates)

- **`utils/project-library/`** ([README](./utils/project-library/README.md)): `project-library` unified pure-black `egui` launcher (`LIBRARY | BOT PANEL`, decoupled via `--no-default-features`) + `project-sync` manifest CLI (also moves the projects folder with `relocate`).
- **`utils/czkawka-lite/`** ([README](./utils/czkawka-lite/README.md)): MIT Czkawka-adapted duplicate/empty/`.bak` `egui` GUI (`czkawka-lite`) + strictly read-only compact-JSON scanner CLI (`czkawka-lite-cli`).
- **`utils/local-bot-control-panel/`** ([README](./utils/local-bot-control-panel/README.md)): Dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord bot panel (`local-bot-panel` standalone + embeddable library).

### Global CLI Installer (`scripts/install-tools.mjs`)

Deploys built release CLIs (`tesla`, `radiant`, `pharos`, `magnetar`, `project-sync`, `czkawka-lite-cli`) and the `vibemaxxer` and `finish-push` commands into `%USERPROFILE%\.vibemaxxer\bin\`, manages Windows User `PATH`, and keeps the old names `antigravity-sync` and `antigravity-library` working, and cleans retired `.exe`s (`status`, `install`, `uninstall`). Never compiles release `.exe`s unless `--build` is explicitly passed.

### T3 Code Actions (`t3.json`)

[t3.json](./t3.json) lists the tools as project actions for [T3 Code](https://t3.codes). Install the tools first (add `--include-gui` for the three desktop apps), add this folder with `t3 project add .`, then import the actions you want from **From t3.json** in the project's actions menu. Skills need no import: T3 Code reads them from each agent.

### Quick Verification & Build Commands

```powershell
# Universal repo verification (zero release EXE builds)
cargo run --quiet --manifest-path utils\tesla\Cargo.toml -- run . --changed --json
cargo run --quiet --manifest-path utils\tesla\Cargo.toml -- hygiene . --json
cargo run --quiet --manifest-path utils\pharos\Cargo.toml -- sync-status --json
cargo run --quiet --manifest-path utils\pharos\Cargo.toml -- tokens .
cargo run --quiet --manifest-path utils\radiant\Cargo.toml -- map .

# Check installer status / deploy built CLIs (add --build only when explicitly authorized)
ant .\scripts\install-tools.mjs status
ant .\scripts\install-tools.mjs install
```

---

## 5. Documentation Website (`website/` → `vx.numb.dev`)

Pure **ANT** static documentation site for Vibemaxxer deployed to `https://vx.numb.dev` via `.github/workflows/deploy-vx.yml` (`website/engine/` synced from `Whomper-Comper/numb.dev`). See [website/README.md](./website/README.md).

```powershell
ant .\website\scripts\build.ts
ant .\website\scripts\dev.ts
ant .\website\tests\website_test.mjs
```

---

## Discord Pings

Get a Discord message when an agent finishes a task that took longer than two minutes. It works in Antigravity and Claude Code and needs no bot.

1. In Discord, open **Server Settings → Integrations → Webhooks**, create a webhook and copy its URL.
2. Turn on **Developer Mode** (Settings → Advanced), right-click your name and choose **Copy User ID**.
3. Put both in `.env` in this folder (see [.env.example](./.env.example)):

   ```ini
   VIBEMAXXER_DISCORD_WEBHOOK_URL=https://discord.com/api/webhooks/...
   VIBEMAXXER_DISCORD_USER_ID=...
   VIBEMAXXER_PING_AFTER_SECS=120
   ```
4. Test it with `vibemaxxer ping`.

A ping names the agent, the project folder and the time taken, for example "Claude Code finished in **my-app** after 12 min". Prompts, code and paths are never sent. Only this `.env` is read, only `discord.com` webhook addresses are accepted, and only your ID can be mentioned. Without a webhook, nothing is sent. Treat the webhook URL as a password: anyone who has it can post to your channel.

---

## Privacy & Security Hygiene

- No personal usernames, real paths, emails, Discord IDs, or API tokens are tracked in this repository.
- Secrets (`.env`) and live access policies (`access-policy.toml`) are gitignored and hard-blocked from agent edits by `safety-guard.mjs`. Copy `.env.example` to `.env` for local SSH key locations, API tokens, and workspace paths.
- Local bridges bind strictly to `127.0.0.1`; MCP tokens are stored as SHA-256 hashes in SQLite.
