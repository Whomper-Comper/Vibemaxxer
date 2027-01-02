# Vibemaxxer (`Vibecode-QOL`)

Changing it? Read [docs/TOOLKIT-GUIDE.md](./docs/TOOLKIT-GUIDE.md) first. Only using its commands? [docs/USING-VIBEMAXXER.md](./docs/USING-VIBEMAXXER.md).

| Path | Contents |
| :--- | :--- |
| `Agent-Instructions/` | Rules, skills, hooks, and the ANT scripts `sync`, `vibemaxxer`, `finish-push` and `chompzilla` ([AGENTS.md](./Agent-Instructions/AGENTS.md)) |
| `actions/` | Plan-first playbooks |
| `claude/` | What only Claude Code needs |
| `scripts/install-tools.mjs` | Installs the built commands and their launchers |
| `t3.json` | T3 Code actions; keep them in step with the commands |
| `utils/` | Rust workspace; most folders have their own `AGENTS.md` |
| `utils/tesla/` | Tests, hygiene, log shortening |
| `utils/radiant/` | Repo map, diff, unfinished work, handoff facts |
| `utils/pharos/` | `.env` keys, installed agent files, toolchains, prompt size |
| `utils/magnetar/` | Disk space, ports, programs, waiting, file locks |
| `utils/project-library/` | Project Library app and the `dyson` command |
| `utils/czkawka-lite/` | Duplicate finder: app and read-only command |
| `utils/local-bot-control-panel/` | Discord bot app, for this computer or a server |
| `utils/toolkit-core/`, `utils/gui-theme/` | Shared code (it finds the projects folder: never hard-code that) and the apps' look |
| `website/` | vx.numb.dev; `engine/` is a copy from `numb-dev`, change it there |
| `Discord-Antigravity-MCP/` | **Deprecated** bot and MCP server, not in the default checks; only when asked |

## Rules

- **No personal data or secrets in Git**: no user names, real e-mail addresses, Discord IDs, tokens, `.env`, live `access-policy.toml` or `bot-panel-config.json`. Write `%USERPROFILE%`, `~`, `os.homedir()`, `YOUR_USER`, `testuser` or `default`. Keep `git config user.email "Whomper-Comper@users.noreply.github.com"`.
- **Never edit** `Discord-Antigravity-MCP/discord-bot/access-policy.toml` or the `.env` beside it, only their `*.example.*` files.
- **After editing `Agent-Instructions/`, `actions/` or `claude/`**: `vibemaxxer sync`, then `pharos sync-status`. Keep `rules/AGENTS.md` under 10,000 B.
- **Check** with `tesla run . --changed`, before a push with `tesla run . --mode full --strict`, text alone with `tesla hygiene .`. Never build a release EXE unless the user asks.
