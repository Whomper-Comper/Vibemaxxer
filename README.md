# Vibemaxxer

Commands, shared instructions and a safety guard for coding with AI agents on Windows. **Antigravity** and **Claude Code** use one setup: the same rules, skills, hooks, playbooks, commands and projects folder, also inside [T3 Code](#t3-code).

- **Agents using the commands** in any project: [docs/USING-VIBEMAXXER.md](./docs/USING-VIBEMAXXER.md)
- **Agents changing this repository**: [docs/TOOLKIT-GUIDE.md](./docs/TOOLKIT-GUIDE.md)

## What is inside

| Command | What it does |
| :--- | :--- |
| [`tesla`](./utils/tesla/README.md) | Runs a project's tests and linters, finds leaked secrets and broken links, shortens long logs |
| [`radiant`](./utils/radiant/README.md) | Maps a repository, sums up its changes, finds repositories with unfinished work, drafts handoffs |
| [`pharos`](./utils/pharos/README.md) | Checks `.env` keys, installed agent files, toolchains and prompt size; changes nothing |
| [`magnetar`](./utils/magnetar/README.md) | Frees disk space, shows ports and running programs, waits until something is ready |
| [`dyson`](./utils/project-library/README.md) | Keeps the list of your projects up to date and prepares a project for every agent |
| [`chompzilla`](./website/content/cli/chompzilla.md) | Checks a server, its logs and its databases |
| [`finish-push`](./website/content/agent/finish-push.md) | Commits, pushes, waits for GitHub Actions and cleans up |
| `vibemaxxer` | Checks and updates this setup, sends Discord pings |

**Window apps:** [Project Library](./utils/project-library/README.md) starts and stops your projects, [Czkawka-Lite](./utils/czkawka-lite/README.md) finds duplicate files, and [Bot Control Panel](./utils/local-bot-control-panel/README.md) runs Discord bots on this computer or on a server.

**For the agents:** [rules, skills and hooks](./Agent-Instructions/README.md), and [playbooks](./actions/README.md) for bigger jobs such as freeing disk space or gathering your projects in one folder. A playbook shows you a plan before it moves or deletes anything.

```text
Vibemaxxer/
├── Agent-Instructions/        # Rules, skills, hooks and scripts for every agent
├── actions/                   # Playbooks
├── claude/                    # What only Claude Code needs
├── docs/                      # Guides for agents
├── scripts/                   # Installer for the commands
├── utils/                     # Rust tools, window apps and the code they share
├── website/                   # Source of vx.numb.dev
├── Discord-Antigravity-MCP/   # Discord bot (deprecated)
├── .env.example               # Template for .env: server access, tokens, Discord pings
└── t3.json                    # Actions for T3 Code
```

## Install

You need Windows 10 or 11, [ANT](https://antjs.org/) (runs the scripts; expected at `%USERPROFILE%\.ant\bin\ant.exe` and on `PATH`) and a current [Rust toolchain](https://rustup.rs/) for `x86_64-pc-windows-msvc`. Links and previews open in [Firefox](https://www.mozilla.org/firefox/) by default.

```powershell
ant .\Agent-Instructions\scripts\sync.mjs --dry-run   # preview
ant .\Agent-Instructions\scripts\sync.mjs             # rules, skills, hooks, playbooks: for every agent found
ant .\scripts\install-tools.mjs install --build       # compile the commands and put them on PATH
vibemaxxer status                                     # in a new terminal: is everything in place?
```

- `sync` writes only files that differ, each after a backup. Shared files go to `%USERPROFILE%\.vibemaxxer\`, rules and skills to `%USERPROFILE%\.gemini\` (Antigravity) and `%USERPROFILE%\.claude\` ([Claude Code](./claude/README.md)). Add `--agent antigravity` or `--agent claude` for one of them. Start a new session in each agent afterwards.
- It also turns off the credit lines that Claude Code adds to commits and pull requests, unless you set them yourself.
- The installer compiles only with `--build`, which an agent may run only if you ask for it. Add `--include-gui` for the window apps. `install-tools.mjs status` shows what is installed, `uninstall` removes it.
- The commands work in PowerShell, CMD and Git Bash. The old names `project-sync`, `antigravity-sync` and `antigravity-library` still work.
- After each `git pull`, run `vibemaxxer sync` (from any folder) and the installer again.

## Safety guard

The guard asks you before an agent pushes, opens or merges a pull request, runs a destructive Git command or builds an EXE. When your own message says "push to GitHub" or "work is finished", pushes in that turn go through without a question. [What it checks, and what still asks](./website/content/agent/hooks.md).

## T3 Code

[T3 Code](https://t3.codes) is an app that runs several coding agents side by side. What Vibemaxxer does there:

- **Guard and pings** work for Claude Code and Antigravity. Antigravity has a separate profile there, which `vibemaxxer sync` covers too; `vibemaxxer status` lists it as "Antigravity in T3".
- **Project actions:** `dyson setup` gives a project a `t3.json` with its run and test commands. In the project's actions menu, one click under **From t3.json** imports each. This repository's own [t3.json](./t3.json) offers the commands above and the window apps: install them first, then add the folder with `t3 project add .`.
- **Handoffs** open the next chat, so you do not have to copy anything.
- **Skills** need no import: T3 Code reads them from each agent.

## Discord pings

Get a Discord message when an agent finishes a task that took longer than two minutes, for example "Claude Code finished in **my-app** after 12 min". No bot is needed.

1. In Discord, open **Server Settings → Integrations → Webhooks**, create a webhook and copy its URL.
2. Turn on **Developer Mode** (Settings → Advanced), right-click your name and choose **Copy User ID**.
3. Put both in `.env` in this folder (template: [.env.example](./.env.example)):

   ```ini
   VIBEMAXXER_DISCORD_WEBHOOK_URL=https://discord.com/api/webhooks/...
   VIBEMAXXER_DISCORD_USER_ID=...
   VIBEMAXXER_PING_AFTER_SECS=120
   ```
4. Test it with `vibemaxxer ping`.

A ping names the agent, the project folder and the time taken, never prompts, code or paths. Only this `.env` is read, only `discord.com` webhook addresses are accepted, and only your ID can be mentioned. Without a webhook, nothing is sent. Treat the URL as a password: anyone who has it can post to your channel.

## Also here

- **Website:** [vx.numb.dev](https://vx.numb.dev) is built with ANT from [website/](./website/README.md) and deployed by `.github/workflows/deploy-vx.yml`.
- **Discord bot (deprecated):** runs Antigravity projects from Discord. It still works, but gets no new work and the default checks skip it. Setup and tests: [its README](./Discord-Antigravity-MCP/README.md).
- **Privacy:** this repository contains no personal names, paths, e-mail addresses, Discord IDs or tokens. `.env` and `access-policy.toml` are ignored by Git, and the guard keeps agents from editing `access-policy.toml` and `discord-bot/.env`.
