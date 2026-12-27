# Vibemaxxer (`Vibecode-QOL`) — Workspace Agent Instructions

- **Modifying Vibemaxxer?** Read [docs/TOOLKIT-GUIDE.md](./docs/TOOLKIT-GUIDE.md) first (architecture invariants, checklists, ANT/Windows pitfalls).
- **Using Vibemaxxer CLIs?** Read [docs/USING-VIBEMAXXER.md](./docs/USING-VIBEMAXXER.md) for fast command & JSON quick-reference.

## Components (16)

| Path | Stack | Binaries / Role |
| :--- | :--- | :--- |
| `Agent-Instructions/` | MD + ANT | Rules (`rules/AGENTS.md`), 11 skills (1 WIP), 2 hooks, `sync.mjs` (all agents), `vibemaxxer.mjs`, `finish-push.mjs`, tests ([AGENTS.md](./Agent-Instructions/AGENTS.md)) |
| `actions/` | MD | 4 plan-first playbooks, installed to `~/.vibemaxxer/actions/` ([README.md](./actions/README.md)) |
| `claude/` | ANT | Claude Code hook adapter, overlay, tests ([README.md](./claude/README.md)) |
| `scripts/install-tools.mjs` | ANT | Deploys built CLIs + `.cmd` shims to `~/.vibemaxxer/bin/` & User `PATH` |
| `t3.json` | JSON | T3 Code project actions for the installed tools; keep commands in step with the CLIs |
| `Discord-Antigravity-MCP/` | Rust + ANT TS | **Deprecated** Discord bot + MCP; not in the default checks ([AGENTS.md](./Discord-Antigravity-MCP/AGENTS.md)) |
| `utils/tesla/` | Rust CLI | **Tesla**: universal multi-stack test runner, static hygiene, log compactor (`run`/`detect`/`hygiene`/`init`/`roll`/`log-stats`) |
| `utils/radiant/` | Rust CLI | **Radiant**: repo mapper, Git diff, parallel multi-repo watch & Rule 8 handoff trail (`map`/`diff`/`watch`/`trail`) |
| `utils/pharos/` | Rust CLI | **Pharos**: read-only `.env` diff, agent sync check, doctor & token audit (`env`/`sync-status`/`doctor`/`tokens`) |
| `utils/magnetar/` | Rust CLI | **Magnetar**: surgical disk/cache/`~/.gemini` cleaner & Win32 port/process killer, file locks (`audit`/`clean`/`ports`/`locks`) |
| `utils/project-library/` | Rust `egui` | `project-library` GUI (`LIBRARY \| BOT PANEL`) + `project-sync` CLI |
| `utils/toolkit-core/` | Rust lib | Shared code: projects folder (never hard-code it), `library.json`, paths, processes, locks |
| `utils/gui-theme/` | Rust lib | Look shared by the three GUIs |
| `utils/czkawka-lite/` | Rust `egui` | MIT Czkawka-adapted duplicate/empty/`.bak` GUI (`czkawka-lite`) + read-only CLI (`czkawka-lite-cli`) |
| `utils/local-bot-control-panel/` | Rust `egui` | Dual-mode Windows Local + Oracle SSH Discord bot panel (`local-bot-panel` bin + embeddable lib) |
| `website/` | ANT | `vx.numb.dev` FMHY-replica docs site (`engine/` synced from `numb-dev`, `build.ts`, `dev.ts`, `tests/website_test.mjs`) |

## Non-Negotiable Monorepo Rules

- **No PII or secrets**: Never commit personal usernames, real emails, Discord IDs, tokens, `.env`, or live `access-policy.toml` / `bot-panel-config.json`. Use `%USERPROFILE%`, `~`, `os.homedir()`, or `YOUR_USER`/`testuser`/`default`. Keep `git config user.email "Whomper-Comper@users.noreply.github.com"`.
- **Immutable policy**: Never edit `Discord-Antigravity-MCP/discord-bot/access-policy.toml` or `.env` (edit `*.example.*` only).
- **Sync**: After editing `Agent-Instructions/`, `actions/` or `claude/`, run `ant .\Agent-Instructions\scripts\sync.mjs` and verify with `pharos sync-status --json`. Keep `rules/AGENTS.md` under `10,000` B.
- **Verify (no release EXE builds per Rule 3)**:
  - Repo-wide: `tesla run . --changed --json` (or `cargo run --quiet --manifest-path .\utils\tesla\Cargo.toml -- run . --changed --json`); full gate: `tesla run . --mode full --strict --json`; hygiene: `tesla hygiene . --json`.
  - Rust CLIs (`tesla`, `radiant`, `pharos`, `magnetar`): `cargo clippy --all-targets -- -D warnings` + `cargo test`.
  - Rust GUIs: the same (+ `cargo check --no-default-features` on `utils/project-library`).
  - ANT suites: `ant .\Agent-Instructions\scripts\sync.mjs --dry-run` + `Agent-Instructions/tests/*_test.mjs` + `claude/tests/claude_adapter_test.mjs` + `website/tests/website_test.mjs`.
