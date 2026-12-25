# Vibemaxxer

A modular quality-of-life toolkit for AI-assisted development with **Antigravity**, **Claude Code**, **ANT (`antjs.org`)**, **Rust**, and **Discord**. Designed for fast workflows, low token overhead, hard safety guardrails, and zero-glow pure-black native tooling.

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
├── docs/
│   ├── USING-VIBEMAXXER.md                   # Operational CLI & workflow manual for agent users
│   └── TOOLKIT-GUIDE.md                      # Architecture & extension guide for maintainers
├── Agent-Instructions/                       # 1. Global Antigravity rules, skills, hooks, scripts & sync
│   ├── rules/AGENTS.md                       # 16 universal agent rules (synced to ~/.gemini/AGENTS.md)
│   ├── skills/                               # 11 progressive-disclosure skills (10 stable + 1 WIP, ~35–45 tokens idle each)
│   ├── hooks/                                # Zero-token PreToolUse guard + long-work Stop pinger
│   ├── tests/                                # Automated ANT tests (hooks, finish_push, installer)
│   └── scripts/                              # finish-push.mjs (global push/clean), sync.mjs & sync.ps1
├── actions/                                  # 2. Copy-paste prompts & plan-first action playbooks
│   ├── README.md                             # Action catalog, invocation guide & template
│   ├── unify-antigravity-library.md          # Project unification, .venv/MCP/path repair & prompts
│   ├── organize-project.md                   # Single-project layout, docs & Delete-Request cleanup
│   ├── clean-computer-and-antigravity.md     # Windows/dev caches, surgical Rust target & ~/.gemini cleanup
│   └── duplicate-and-tidiness-audit.md       # Read-only Czkawka duplicate, empty & .bak audit
├── claude/                                   # Claude Code adapter (same rules, skills, hooks & actions → ~/.claude)
├── scripts/
│   └── install-tools.mjs                     # Installer — deploys CLI EXEs + finish-push.cmd to User PATH
├── Discord-Antigravity-MCP/                  # 3. Discord bot, GitHub feed, Web UI/Activity & MCP
│   ├── discord-bot/                          # Rust bot (serenity + axum + rusqlite + rust-embed)
│   ├── mcp/                                  # ANT TypeScript stdio MCP server + per-user installer
│   ├── Start-Discord-Bot.cmd                 # One-click bot launcher
│   └── Create-Desktop-Shortcut.cmd           # Creates a Windows Desktop shortcut
└── utils/                                    # 4. 4 merged agent CLIs + 3 native egui desktop GUIs
    ├── tesla/                                # Tesla — multi-stack test runner, hygiene & log compactor
    ├── radiant/                              # Radiant — repo map, Git diff, multi-repo watch & handoff trail
    ├── pharos/                               # Pharos — read-only .env diff, sync-status, doctor & token audit
    ├── magnetar/                             # Magnetar — surgical disk/~/.gemini cleaner & Win32 port/process ops
    ├── antigravity-launcher/                 # Native egui project launcher GUI (LIBRARY | BOT PANEL) & sync CLI
    ├── czkawka-lite/                         # MIT Czkawka duplicate/empty/.bak GUI + read-only agent CLI
    └── local-bot-control-panel/              # Dual-mode Windows Local + Oracle SSH Discord bot panel
└── website/                                  # 5. vx.numb.dev ANT 17.0 docs site & CI deploy workflow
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

- **16 Universal Rules (`rules/AGENTS.md`)**: Token-optimized (~9.1 KB, well under the 24 KB cap) covering short plain chat replies vs. detailed plans/docs/handoffs, Rule 2 GitHub push + `"work is finished"` ship flow, Rule 3 EXE build gate, ANT JS/TS default, Firefox default, Rule 8 handoffs + `Delete-Request`, Rule 14 session-scoped Discord MCP, Rule 15 pure-black zero-glow UI & clean product copy (no meta-leaks), and Rule 16 library sync.
- **11 Progressive-Disclosure Skills (`skills/`)**: `ant-js`, `antigravity-library`, `bug-hunt`, `disk-cleanup`, `docs-sync`, `project-bootstrap`, `project-organizer`, `session-handoff`, `ssh-remote-ops` *(WIP)*, `universal-test`, `windows-exe-release`.
- **Zero-Token Lifecycle Hooks (`hooks/`)**:
  - `safety-guard.mjs` (`PreToolUse`): hard-denies edits to `access-policy.toml` or `discord-bot/.env`, and forces confirmation (`force_ask`) on `git push`, `finish-push push`, `install-tools --build`, destructive Git ops, and EXE builders.
  - `long-work-ping.mjs` (`PreInvocation` + `Stop`): pings Discord when a turn exceeds the threshold (default `120s`), failing silently if offline.

### Deploy to `~/.gemini/`

For Claude Code (`~/.claude`), see [claude/README.md](./claude/README.md).

```powershell
ant .\Agent-Instructions\scripts\sync.mjs --dry-run
ant .\Agent-Instructions\scripts\sync.mjs
```

---

## 2. Reusable Agent Actions (`actions/`)

Plan-first copy-paste playbooks synced to `%USERPROFILE%\.gemini\config\actions\` and triggered automatically via skills. See [actions/README.md](./actions/README.md).

- **`unify-antigravity-library.md`**: Discover scattered projects, group into `%USERPROFILE%\Downloads\Antigravity\<group>\`, repair `.venv`/`mcp_config.json`/paths, and sync `library.json`.
- **`organize-project.md`**: Single-project minimal-churn reorganization (`git mv`, docs/`.gitignore`, 3-tier `Delete-Request`).
- **`clean-computer-and-antigravity.md`**: Tiered Windows/dev caches, surgical Rust `target/` cleanup (preserving release `.exe`s), and safe `~/.gemini` cleanup.
- **`duplicate-and-tidiness-audit.md`**: Strictly read-only BLAKE3 duplicate, empty folder/file, and `.bak` audit via `czkawka-lite-cli`.

---

## 3. Discord Bot, MCP Server & Activity UI (`Discord-Antigravity-MCP/`)

Remote-control Antigravity projects from Discord with immutable `access-policy.toml` isolation, delegated guest quotas, GitHub commit alerts, session-scoped MCP, and an embedded pure-black Web UI / Discord Activity. See [Discord-Antigravity-MCP/README.md](./Discord-Antigravity-MCP/README.md).

```powershell
cd Discord-Antigravity-MCP\discord-bot
Copy-Item .env.example .env
Copy-Item access-policy.example.toml access-policy.toml
# Edit .env and access-policy.toml, then launch from parent folder:
cd ..
.\Start-Discord-Bot.cmd

# Install ANT MCP server into ~/.gemini/config/mcp_config.json
cd mcp
ant .\install.mjs --profile default --token <YOUR_PROFILE_MCP_TOKEN>
```

---

## 4. Utilities (`utils/`)

### Core Agent CLIs (4 Merged Crates)

- **`utils/tesla/` — Tesla** ([README](./utils/tesla/README.md)): Universal multi-stack test runner, static hygiene scanner, and log compactor (`tesla run|detect|hygiene|init|roll|log-stats`). Auto-compacts failing test tails (ANSI strip, `[×N]` dedup, external stack-frame folding), kills hung trees via Windows Job Objects, and blocks Rule 3 EXE builders.
- **`utils/radiant/` — Radiant** ([README](./utils/radiant/README.md)): Repo intelligence & handoff CLI (`radiant map|diff|watch|trail`). Budget-capped `.gitignore`-aware repo map & public symbols, compact Git diff summary, `rayon`-parallel multi-repo sentinel, and Rule 8 handoff generator with live ports (via `magnetar`) and Tier A/B triage.
- **`utils/pharos/` — Pharos** ([README](./utils/pharos/README.md)): 100% read-only diagnostics CLI (`pharos env|sync-status|doctor|tokens`). Secret-safe `.env` key diff, BLAKE3 `~/.gemini` sync-drift check, toolchain/Git-email/MCP/`.venv` doctor, and Antigravity per-turn prompt vs. lazy MCP token auditor.
- **`utils/magnetar/` — Magnetar** ([README](./utils/magnetar/README.md)): Windows ops CLI (`magnetar audit|clean|ports list|check|kill`). Parallel junction-safe surgical build/cache/`~/.gemini` cleaner (verifying surviving `target/release/*.exe`s) and native Win32 listening-port watcher & safe process-tree killer.

### Native Pure-Black Desktop GUIs & Companion CLIs (3 Crates)

- **`utils/antigravity-launcher/`** ([README](./utils/antigravity-launcher/README.md)): `antigravity-library` unified pure-black `egui` launcher (`LIBRARY | BOT PANEL`, decoupled via `--no-default-features`) + `antigravity-sync` manifest CLI.
- **`utils/czkawka-lite/`** ([README](./utils/czkawka-lite/README.md)): MIT Czkawka-adapted duplicate/empty/`.bak` `egui` GUI (`czkawka-lite`) + strictly read-only compact-JSON scanner CLI (`czkawka-lite-cli`).
- **`utils/local-bot-control-panel/`** ([README](./utils/local-bot-control-panel/README.md)): Dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord bot panel (`local-bot-panel` standalone + embeddable library).

### Global CLI Installer (`scripts/install-tools.mjs`)

Deploys built release CLIs (`tesla`, `radiant`, `pharos`, `magnetar`, `antigravity-sync`, `czkawka-lite-cli`) + `finish-push.cmd` shim into `%USERPROFILE%\.vibemaxxer\bin\`, manages Windows User `PATH`, and cleans retired legacy `.exe`s (`status`, `install`, `uninstall`). Never compiles release `.exe`s unless `--build` is explicitly passed.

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

Pure **ANT 17.0** static documentation site for Vibemaxxer deployed to `https://vx.numb.dev` via `.github/workflows/deploy-vx.yml` (`website/engine/` synced from `Whomper-Comper/numb.dev`). See [website/README.md](./website/README.md).

```powershell
ant .\website\scripts\build.ts
ant .\website\scripts\dev.ts
ant .\website\tests\website_test.mjs
```

---

## Privacy & Security Hygiene

- No personal usernames, real paths, emails, Discord IDs, or API tokens are tracked in this repository.
- Secrets (`.env`) and live access policies (`access-policy.toml`) are gitignored and hard-blocked from agent edits by `safety-guard.mjs`. Copy `.env.example` to `.env` for local SSH key locations, API tokens, and workspace paths.
- Local bridges bind strictly to `127.0.0.1`; MCP tokens are stored as SHA-256 hashes in SQLite.
