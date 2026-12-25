---
title: Task → Tool Quick Router
subtitle: Single lookup table for Vibemaxxer's installed CLIs in %USERPROFILE%\.vibemaxxer\bin\.
category: CLIs
icon: compass
---

Always pass `--json` when parsing structured output to minimize token overhead.

| Goal | Command | Mutates? |
| --- | --- | --- |
| Check the whole setup (tools, agents, library, repos) | `vibemaxxer status` | No |
| Install rules, skills, hooks & playbooks for every agent | `vibemaxxer sync` | Yes |
| Cold-start repo map (tree, stacks, docs, symbols, git) | `radiant map . --budget 120` | No |
| Inspect staged, unstaged, untracked & unpushed Git state | `radiant diff . --json` | No |
| Multi-repo dirty/unpushed/stash/worktree watch | `radiant watch --only-alerts --json` | No |
| Generate Rule 8 handoff trail (Git, TODOs, ports, triage) | `radiant trail .` (`--write HANDOFF.md`) | Only `--write` |
| Run scoped tests + lint + static hygiene on changed targets | `tesla run . --changed --json` | No |
| Run full pre-push / bug-hunt verification suite | `tesla run . --mode full --strict --json` | No |
| Fast static hygiene (secrets, PII paths, caps, links) | `tesla hygiene . --json` | No |
| Compact noisy compiler/test/runtime logs | `tesla roll <file> --budget 60 --json` | No |
| Diff `.env` vs `.env.example` keys (zero values printed) | `pharos env . --json` | No |
| Verify each agent's installed files | `pharos sync-status --json` | No |
| Check toolchains, noreply email, MCP paths & `.venv`s | `pharos doctor . --json` | No |
| See what each agent loads into every conversation | `pharos tokens .` | No |
| Audit surgical builds, logs, dev caches & `~/.gemini` | `magnetar audit --scope all --json` | No |
| Execute approved surgical clean (keeps release `.exe`s) | `magnetar clean --tier1 --dry-run --json` | Yes (gated) |
| List Win32 TCP listeners matched to `library.json` | `magnetar ports list --json` | No |
| Check whether dev ports are free | `magnetar ports check 3000 5173 --json` | No |
| Kill stuck process tree safely by port or PID | `magnetar ports kill --port 3000 --dry-run --json` | Yes (gated) |
| Sync & validate `library.json` | `project-sync sync` / `validate` | Yes |
| Move the projects folder, leaving a link | `project-sync relocate --to <dir> --dry-run` | Yes |
| Read-only duplicate / empty / `.bak` scan | `czkawka-lite-cli scan dup --dir <dir> --json` | No |
| Pre-push audit / authorized GitHub push | `finish-push audit --json` / `push ...` | Yes (Rule 2) |

::: tip Fallback Before Installing
If a CLI is not yet deployed on `PATH`, run it via Cargo:
`cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\<tool>\Cargo.toml" -- <subcommand>`
:::
