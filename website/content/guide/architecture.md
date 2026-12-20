---
title: Architecture
subtitle: How Vibemaxxer's 4 top-level areas and 11 maintained components interlock.
category: Guide
icon: layers
---

## Component Map (11)

Vibemaxxer consolidated 9 standalone CLIs into 4 cohesive Rust crates alongside global rules/skills/hooks, reusable actions, Discord MCP, and 3 native `egui` GUIs:

| # | Path | Stack | Binaries / Role |
| --- | --- | --- | --- |
| 1 | `Agent-Instructions/` | MD + ANT 17.0 | 16 rules, 11 skills, 2 hooks, `finish-push.mjs`, `sync.mjs`/`sync.ps1` |
| 2 | `actions/` | Markdown | 4 plan-first playbooks synced to `%USERPROFILE%\.gemini\config\actions\` |
| 3 | `scripts/install-tools.mjs` | ANT 17.0 | Deploys built CLIs + `finish-push.cmd` to `%USERPROFILE%\.vibemaxxer\bin\` |
| 4 | `Discord-Antigravity-MCP/` | Rust + ANT TS | Discord bot, SQLite, GitHub watcher, Web UI/Activity & stdio MCP |
| 5 | `utils/tesla/` | Rust 2024 | `tesla` — test runner, hygiene scanner, log compactor |
| 6 | `utils/radiant/` | Rust 2024 | `radiant` — repo map, Git diff, multi-repo watch & handoff trail |
| 7 | `utils/pharos/` | Rust 2024 | `pharos` — read-only `.env` diff, sync-status, doctor & token audit |
| 8 | `utils/magnetar/` | Rust 2024 | `magnetar` — surgical disk cleaner & Win32 port/process ops |
| 9 | `utils/antigravity-launcher/` | Rust `egui` | `antigravity-library` GUI + `antigravity-sync` CLI |
| 10 | `utils/czkawka-lite/` | Rust `egui` | `czkawka-lite` GUI + read-only `czkawka-lite-cli` |
| 11 | `utils/local-bot-control-panel/` | Rust `egui` | `local-bot-panel` dual-mode Windows/Oracle bot panel (bin + lib) |

## Key Interlocks

- `Agent-Instructions/scripts/sync.mjs` deploys rules, skills, hooks, `finish-push.mjs`, and `actions/` into `%USERPROFILE%\.gemini\`.
- `pharos sync-status --json` BLAKE3-verifies every synced file against the repository.
- `finish-push.mjs` invokes prebuilt `tesla` for `hygiene` and `--test` before authorized pushes.
- `radiant` imports `magnetar` as a direct path crate for zero-subprocess Win32 port detection in `radiant trail`.
- `antigravity-launcher` embeds `local-bot-control-panel` behind the optional `bot-panel` Cargo feature (`cargo check --no-default-features` stays decoupled).
- Each crate under `utils/` stays standalone (not a root Cargo workspace) so `tesla run . --changed --json` only tests touched crates.
