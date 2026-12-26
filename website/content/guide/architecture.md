---
title: Architecture
subtitle: How Vibemaxxer's 14 components fit together.
category: Guide
icon: layers
---

## Component Map (14)

Vibemaxxer consolidated 9 standalone CLIs into 4 cohesive Rust crates alongside global rules/skills/hooks, reusable actions, and 3 native `egui` GUIs:

| # | Path | Stack | Binaries / Role |
| --- | --- | --- | --- |
| 1 | `Agent-Instructions/` | MD + ANT | 16 rules, 11 skills, 2 hooks, `sync.mjs`, `vibemaxxer.mjs`, `finish-push.mjs` |
| 2 | `actions/` | Markdown | 4 plan-first playbooks installed to `%USERPROFILE%\.vibemaxxer\actions\` |
| 3 | `scripts/install-tools.mjs` | ANT | Deploys built CLIs + command shims to `%USERPROFILE%\.vibemaxxer\bin\` |
| 4 | `Discord-Antigravity-MCP/` | Rust + ANT TS | Deprecated Discord bot & stdio MCP server |
| 5 | `utils/tesla/` | Rust 2024 | `tesla` — test runner, hygiene scanner, log compactor |
| 6 | `utils/radiant/` | Rust 2024 | `radiant` — repo map, Git diff, multi-repo watch & handoff trail |
| 7 | `utils/pharos/` | Rust 2024 | `pharos` — read-only `.env` diff, sync-status, doctor & token audit |
| 8 | `utils/magnetar/` | Rust 2024 | `magnetar` — surgical disk cleaner, Win32 port/process ops & file locks |
| 9 | `utils/project-library/` | Rust `egui` | `project-library` GUI + `project-sync` CLI |
| 10 | `utils/czkawka-lite/` | Rust `egui` | `czkawka-lite` GUI + read-only `czkawka-lite-cli` |
| 11 | `utils/local-bot-control-panel/` | Rust `egui` | `local-bot-panel` dual-mode Windows/Oracle bot panel (bin + lib) |
| 12 | `utils/toolkit-core/` | Rust lib | Code shared by every tool: projects folder, `library.json`, paths, processes |
| 13 | `utils/gui-theme/` | Rust lib | Look shared by the three desktop apps |
| 14 | `claude/` | ANT + MD | Claude Code hook adapter and overlay |

## Key Interlocks

- `Agent-Instructions/scripts/sync.mjs` installs hooks, scripts and playbooks once to `%USERPROFILE%\.vibemaxxer\`, and rules and skills to each agent (`~/.gemini`, `~/.claude`).
- `pharos sync-status --json` verifies the installed files of every agent against the repository.
- `finish-push.mjs` invokes prebuilt `tesla` for `hygiene` and `--test` before authorized pushes.
- `radiant` imports `magnetar` as a direct path crate for zero-subprocess Win32 port detection in `radiant trail`.
- `project-library` embeds `local-bot-control-panel` behind the optional `bot-panel` Cargo feature (`cargo check --no-default-features` stays decoupled).
- `utils/` is one Cargo workspace, so shared dependencies compile once; `tesla run . --changed --json` tests only the changed crates and those that depend on them.
