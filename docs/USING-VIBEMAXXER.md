# Using Vibemaxxer — AI Agent Operational Guide

This guide is for AI agents **using** Vibemaxxer's installed CLIs, scripts, skills, and playbooks on any local repository.

> Looking to **modify or extend** Vibemaxxer itself? Read [docs/TOOLKIT-GUIDE.md](./TOOLKIT-GUIDE.md) instead.

---

## 1. Task → Tool Quick Router

Prefer installed binaries on `PATH` (`%USERPROFILE%\.vibemaxxer\bin\`). Always pass `--json` when parsing structured output to minimize token usage.

| Goal | Command | Mutates Disk/Git? |
| :--- | :--- | :---: |
| Check the whole setup: tools, agents, project library, repos | `vibemaxxer status` | No |
| Send the user a Discord message (only when asked) | `vibemaxxer ping "<message>"` | Sends |
| Install or update rules, skills, hooks & playbooks for every agent | `vibemaxxer sync` (`--dry-run` first) | Yes |
| Cold-start repo map (tree, stacks, docs, symbols, git) | `radiant map . --budget 120` | No |
| Inspect staged, unstaged, untracked & unpushed Git state | `radiant diff . --json` | No |
| Check all local repos for dirty trees, unpushed commits, stashes, worktrees | `radiant watch --only-alerts --json` | No |
| Gather Rule 8 handoff trail (Git, new `TODO`s, active ports, Tier A/B triage) | `radiant trail .` (`--write HANDOFF.md`) | Only `--write` |
| Run scoped tests + lint + static hygiene on changed targets | `tesla run . --changed --json` | No |
| Run full pre-push / bug-hunt verification suite | `tesla run . --mode full --strict --json` | No |
| Run fast static hygiene only (secrets, PII paths, `AGENTS.md` cap, links) | `tesla hygiene . --json` | No |
| Compact noisy compiler/test/runtime logs into an error block | `tesla roll <file> --budget 60 --json` | No |
| Summarize error/warn counts & top repeated log lines | `tesla log-stats <file> --json` | No |
| Diff `.env` vs `.env.example` keys (zero secret values printed) | `pharos env . --json` | No |
| Verify each agent's installed files against `Agent-Instructions/` | `pharos sync-status --json` | No |
| Check toolchains, Git noreply email, MCP server paths & `.venv`s | `pharos doctor . --json` | No |
| See what each agent loads into every conversation, and its cost | `pharos tokens .` | No |
| Audit surgical builds, logs, dev caches & `~/.gemini` bloat | `magnetar audit --scope all --json` | No |
| Execute approved surgical cleanup (preserves `target/release/*.exe`) | `magnetar clean --tier1 --dry-run --json` | Yes *(gated)* |
| Find which program holds a file or folder open | `magnetar locks <path> --json` | No |
| List active Win32 TCP listeners matched to `library.json` | `magnetar ports list --json` | No |
| Check whether port(s) are free before launching a dev server | `magnetar ports check 3000 5173 --json` | No |
| Safely kill a stuck process tree by port or PID (system PIDs blocked) | `magnetar ports kill --port 3000 --dry-run --json` | Yes *(gated)* |
| Sync & validate `library.json` in the projects folder | `project-sync sync` + `project-sync validate` | Yes |
| Move the whole projects folder, leaving a link at the old path | `project-sync relocate --to <dir> --dry-run` | Yes |
| Read-only duplicate, empty folder/file & `.bak` scan | `czkawka-lite-cli scan dup --dir <dir> --json` | No |
| Pre-push audit / authorized GitHub commit+push / post-push clean | `finish-push audit --json` / `finish-push push ...` | Yes *(Rule 2)* |

**Fallback if a CLI is not yet built/installed on `PATH`**:
```powershell
cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\<tool>\Cargo.toml" -- <subcommand> ...
```
*(Replace `<tool>` with `tesla`, `radiant`, `pharos`, or `magnetar`. Never run `cargo build --release` unless authorized under Rule 3.)*

---

## 2. Detailed CLI Reference

### A. **Tesla** (`tesla`) — Testing, Hygiene & Log Compaction
- `tesla run [dir]` — Auto-detects Rust, ANT JS/TS, Node/pnpm, Python, `Agent-Instructions`, and optional `.tesla.toml` (or legacy `.vibetest.toml`) checks.
  - Key flags: `--changed`, `--mode quick|standard|full`, `--strict`, `--only rust,ant`, `--skip fmt,clippy`, `--filter <substr>`, `--timeout <sec>`, `--fail-fast`, `--no-hygiene`, `--json`, `--pretty`, `--verbose`, `--max-lines <N>`.
  - `--changed` covers changed crates and the crates that depend on them. Light checks run beside one cargo command at a time.
  - Token contract: Passing checks omit `output_tail`; failing checks auto-strip ANSI, fold external stack frames (`node_modules`, `.cargo/registry`, `site-packages`, `/rustc/`), and collapse repeats into `[×N]`.
  - Safety: Mechanically blocks Rule 3 EXE builders (`ant compile`, `cargo build --release`, `pyinstaller`, `nuitka`, `electron-builder`, `tauri build`, `iscc`, `makensis`) and terminates hung process trees via Windows Job Objects.
- `tesla hygiene [dir] [--strict] [--json]` — Checks tracked secrets, hardcoded `C:\Users\<real_user>\` paths, `rules/AGENTS.md` byte cap (`19,000` B warn / `24,000` B error), broken Markdown links, and `library.json` integrity. Inline suppress marker: `// tesla:ignore` (legacy `// vibetest:ignore` also honored).
- `tesla detect [dir] [--mode ...] [--json]` — Lists discovered targets without running checks.
- `tesla init [dir] [--force]` — Writes a starter `.tesla.toml`.
- `tesla roll [file|-] [--budget 80] [--context 2] [--keep-external] [--json]` — Strips ANSI/`\r`, folds external stack frames, deduplicates timestamps/hex pointers into `[×N]`, extracts error blocks, and enforces `--budget`.
- `tesla log-stats [file|-] [--json]` — Emits line/error/warning counts and top 10 repeated normalized signatures.
- **Exit codes**: `0` pass, `1` check/hygiene failure, `2` CLI/config error.

### B. **Radiant** (`radiant`) — Repo Context, Git Watch & Handoffs
- `radiant map [dir] [--budget 120] [--depth 4] [--no-symbols] [--no-git] [--json|--md]` — `.gitignore`-aware tree, detected stacks, root-prioritized key docs & entrypoints (capped inline at 8 + `(+N more)`), public symbols (Rust/JS/TS/Python, capped at `<= 140` chars/line), and Git summary.
- `radiant diff [dir] [--json|--md]` — Staged, unstaged, untracked, unpushed commits, and `diff --stat`.
- `radiant watch [--root <dir>...] [--library <json>] [--no-default-roots] [--only-alerts] [--with-sizes] [--fail-on-alerts] [--json]` — Parallel scan across `Vibecode-QOL`, the projects folder, and `library.json`; flags unpushed commits, dirty trees, stashes, secondary worktrees, detached HEAD, and non-noreply Git emails (never leaks raw emails).
- `radiant trail [dir] [--write <file>] [--force] [--no-ports] [--json|--md]` — Rule 8 handoff generator combining Git state, newly added `TODO`/`FIXME`/`HACK`/`todo!`/`unimplemented!` markers with file/line numbers, active project ports (via `magnetar` in-process), and Tier A (safe temp) vs. Tier B (`Delete-Request`) untracked triage.

### C. **Pharos** (`pharos`) — Read-Only Environment & Token Diagnostics
- `pharos env [dir] [--json]` — Diffs `.env` against `.env.example`/`.env.template`/`.env.sample` (missing, extra, empty, duplicate keys, `.gitignore` status). **Never stores or prints secret values.** Exit `1` if issues found.
- `pharos sync-status [--agent antigravity|claude|all] [--source <dir>] [--home <dir>] [--json]` — Checks every file installed by `sync.mjs`: shared files in `~/.vibemaxxer`, then each agent (default: those found). Exit `1` on drift or cap breach.
- `pharos doctor [dir] [--agent …] [--scan-library] [--json]` — Probes `ant`, `rustc`, `cargo`, `git`, `python`, `firefox`, `gh`, `tesla`; checks Git noreply email privacy, MCP server paths in `~/.gemini/config/mcp_config.json` and `~/.claude.json` (never reads `env` values), and `.venv` health (`--scan-library` scans all `library.json` entries).
- `pharos tokens [workspace] [--agent …] [--gemini-root <dir>] [--top 10] [--json]` — What each agent loads into every conversation: rules, workspace instructions (with `@` imports for Claude Code), skill and command descriptions, and Antigravity's lazy MCP tool names, cached schemas and brain disk use. JSON is keyed by agent.

### D. **Magnetar** (`magnetar`) — Windows Disk Cleanup & Win32 Port/Process Ops
- `magnetar audit [--scope repo|gemini|caches|all] [--repo <dir>] [--library <dir>] [--gemini-root <dir>] [--active-conv <id>] [--json]` — Parallel, NTFS-junction-safe read-only audit of Tier 1 (surgical Rust `target/debug` + release intermediates, framework caches, untracked logs, pip/uv/npm/CrashDumps) and Tier 2 (`~/.gemini` old chat media/scratch/backups, Cargo cache, GPU shader caches).
- `magnetar clean [--scope ...] [--tier1] [--builds] [--logs] [--caches] [--gemini-media] [--gemini-scratch] [--gemini-backups] [--cargo-cache] [--shader-cache] [--dry-run|-n] [--json]` — Refuses to delete unless explicit category flags are passed; always verifies every `target/release/*.exe` and `*.dll` survives with size `> 0`; hard-protects `.git/`, `.env`, `access-policy.toml`, active conversation, `.md`, `.jsonl`, `conversations/`, `config/`, `AGENTS.md`, `mcp/`, and `bin/`.
- `magnetar locks <path> [--json]` — Programs holding a file or folder open, including anything inside it. Exit `0` = none, `1` = held. Closes nothing.
- `magnetar ports list [--port N] [--project <substr>] [--library <json>] [--json]` — Native Win32 TCP v4/v6 listener table matched to `library.json` projects (~10ms, zero PowerShell overhead).
- `magnetar ports check <port...> [--library <json>] [--json]` — Exit `0` if all ports are free, `1` if any port is busy.
- `magnetar ports kill (--port N | --pid P) [--no-tree] [--dry-run|-n] [--json]` — Terminates descendant tree leaves-first; hard-blocks system PIDs (`0`, `4`, `svchost.exe`, `explorer.exe`, `lsass.exe`, etc.) and its own PID.

### E. **Companion Tools & Workflows**
- **`finish-push`** (shim for `ant "%USERPROFILE%\.vibemaxxer\scripts\finish-push.mjs"`):
  - `finish-push audit --json` (read-only status + hygiene + build/log/worktree cleanup sizes)
  - `finish-push push --title "<title>" --bullet "<change>" [--test] [--pr] [--clean-builds] [--dry-run] --json` *(Rule 2 gated)*
  - `finish-push clean --builds|--logs|--worktrees|--all [--dry-run] --json` *(ask user first with sizes/paths)*
- **`vibemaxxer`**: `status [--json]` (exit `1` if something needs fixing), `sync [--agent antigravity|claude|all] [--dry-run]`, `ping ["message"]`
- **`project-sync`** (older name `antigravity-sync` still works): `sync [--prune|--dry-run]`, `validate`, `relocate --to <dir> [--dry-run]`, `list [--group <g>] [--json|--pretty]`, `set-profile ...`
- **`czkawka-lite-cli`**: Strictly read-only `scan dup|empty-folders|empty-files|temp --dir <path> [--json|--pretty]`
- **Synced Action Playbooks** (`%USERPROFILE%\.vibemaxxer\actions\`): `clean-computer-and-agents.md`, `duplicate-and-tidiness-audit.md`, `organize-project.md`, `unify-project-library.md` — always run plan-first (`/plan`).
