---
title: Pharos
subtitle: 100% read-only diagnostics CLI for .env diffs, ~/.gemini BLAKE3 sync, doctor & token audits.
category: CLIs
icon: search
---

Crate: `utils/pharos/` (Rust 2024 + `blake3`). Strictly read-only — never mutates files or prints secret values.

## Subcommands

- ⚡ `pharos env [dir] [--json]` — diffs `.env` against `.env.example`/`.env.template`/`.env.sample` (missing, extra, empty, duplicate keys, `.gitignore` status). Never stores or prints values. Exit `1` if issues found.
- ⚡ `pharos sync-status [--source <dir>] [--target <dir>] [--json]` — BLAKE3-verifies every file managed by `Agent-Instructions/scripts/sync.mjs` against `%USERPROFILE%\.gemini\`. Exit `1` on drift or cap breach.
- ⚡ `pharos doctor [dir] [--scan-library] [--json]` — probes `ant`, `rustc`, `cargo`, `git`, `python`, `firefox`, `gh`, `tesla`; checks Git noreply email privacy, `mcp_config.json` path validity (never reads `env` values), and `.venv` health.
- ⚡ `pharos tokens [workspace] [--top 10] [--json]` — separates true per-turn fixed prompt overhead (`Global AGENTS.md`, `Workspace AGENTS.md`, idle skill headers, lazy MCP tool-name stubs) from cached MCP JSON schemas and `~/.gemini/antigravity/brain` disk breakdown.
