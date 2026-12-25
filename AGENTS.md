# Vibemaxxer (`Vibecode-QOL`) — Workspace Agent Instructions

- **Modifying Vibemaxxer?** Read [docs/TOOLKIT-GUIDE.md](./docs/TOOLKIT-GUIDE.md) first (architecture invariants, checklists, ANT/Windows pitfalls).
- **Using Vibemaxxer CLIs?** Read [docs/USING-VIBEMAXXER.md](./docs/USING-VIBEMAXXER.md) for fast command & JSON quick-reference.

## Components (13)

| Path | Stack | Binaries / Role |
| :--- | :--- | :--- |
| `Agent-Instructions/` | MD + ANT | Global rules (`rules/AGENTS.md`), 11 skills (10 stable + 1 WIP), 2 hooks, `finish-push.mjs`, `sync.mjs`/`sync.ps1`, ANT tests ([AGENTS.md](./Agent-Instructions/AGENTS.md)) |
| `actions/` | MD | 4 copy-paste plan-first playbooks synced to `~/.gemini/config/actions/` ([README.md](./actions/README.md)) |
| `claude/` | ANT | Claude Code: same rules, skills, hooks, actions → `~/.claude` ([README.md](./claude/README.md)) |
| `scripts/install-tools.mjs` | ANT | Deploys built CLIs + `finish-push.cmd` to `%USERPROFILE%\.vibemaxxer\bin\` & User `PATH`; cleans retired legacy EXEs |
| `Discord-Antigravity-MCP/` | Rust + ANT TS | Discord bot + SQLite + GitHub feed + Web UI/Activity + stdio MCP ([AGENTS.md](./Discord-Antigravity-MCP/AGENTS.md)) |
| `utils/tesla/` | Rust CLI | **Tesla**: universal multi-stack test runner, static hygiene, log compactor (`run`/`detect`/`hygiene`/`init`/`roll`/`log-stats`) |
| `utils/radiant/` | Rust CLI | **Radiant**: repo mapper, Git diff, parallel multi-repo watch & Rule 8 handoff trail (`map`/`diff`/`watch`/`trail`) |
| `utils/pharos/` | Rust CLI | **Pharos**: read-only `.env` diff, `~/.gemini` BLAKE3 sync check, doctor & token auditor (`env`/`sync-status`/`doctor`/`tokens`) |
| `utils/magnetar/` | Rust CLI | **Magnetar**: surgical disk/cache/`~/.gemini` cleaner & Win32 listening-port/process killer (`audit`/`clean`/`ports`) |
| `utils/antigravity-launcher/` | Rust `egui` | `antigravity-library` unified GUI (`LIBRARY \| BOT PANEL`, `--no-default-features` decoupled) + `antigravity-sync` CLI |
| `utils/czkawka-lite/` | Rust `egui` | MIT Czkawka-adapted duplicate/empty/`.bak` GUI (`czkawka-lite`) + read-only CLI (`czkawka-lite-cli`) |
| `utils/local-bot-control-panel/` | Rust `egui` | Dual-mode Windows Local + Oracle SSH Discord bot panel (`local-bot-panel` bin + embeddable lib) |
| `website/` | ANT 17.0 | `vx.numb.dev` FMHY-replica docs site (`engine/` synced from `numb-dev`, `build.ts`, `dev.ts`, `tests/website_test.mjs`) |

## Non-Negotiable Monorepo Rules

- **No PII or secrets**: Never commit personal usernames, real emails, Discord IDs, tokens, `.env`, or live `access-policy.toml` / `bot-panel-config.json`. Use `%USERPROFILE%`, `~`, `os.homedir()`, or `YOUR_USER`/`testuser`/`default`. Keep `git config user.email "Whomper-Comper@users.noreply.github.com"`.
- **Immutable policy**: Never edit `Discord-Antigravity-MCP/discord-bot/access-policy.toml` or `.env` (edit `*.example.*` only).
- **Sync global customizations**: After editing `Agent-Instructions/` or `actions/`, run `ant .\Agent-Instructions\scripts\sync.mjs` (Antigravity) + `ant .\claude\scripts\sync-claude.mjs` (Claude Code) and verify with `pharos sync-status --json`. Keep `rules/AGENTS.md` well under `19,000` B warn / `24,000` B cap.
- **Verify (no release EXE builds per Rule 3)**:
  - Repo-wide: `tesla run . --changed --json` (or `cargo run --quiet --manifest-path .\utils\tesla\Cargo.toml -- run . --changed --json`); full gate: `tesla run . --mode full --strict --json`; hygiene: `tesla hygiene . --json`.
  - Rust CLIs (`tesla`, `radiant`, `pharos`, `magnetar`): `cargo clippy --all-targets -- -D warnings` + `cargo test`.
  - Rust GUIs / bot: `cargo clippy --all-targets` + `cargo test` (+ `cargo check --no-default-features` on `utils/antigravity-launcher`).
  - ANT suites: `ant .\Agent-Instructions\scripts\sync.mjs --dry-run` + `Agent-Instructions/tests/*_test.mjs` + `claude/tests/claude_adapter_test.mjs` + `Discord-Antigravity-MCP/mcp/test/mcp_test.mjs` + `website/tests/website_test.mjs`.
