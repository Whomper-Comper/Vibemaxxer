---
title: Pharos
subtitle: 100% read-only diagnostics CLI for .env diffs, agent sync checks, doctor & token audits.
category: CLIs
icon: search
---

Crate: `utils/pharos/` (Rust 2024 + `blake3`). Strictly read-only — never mutates files or prints secret values.

## Subcommands

- ⚡ `pharos env [dir] [--json]` — diffs `.env` against `.env.example`/`.env.template`/`.env.sample` (missing, extra, empty, duplicate keys, `.gitignore` status). Never stores or prints values. Exit `1` if issues found.
- ⚡ `pharos sync-status [--agent antigravity|claude|all] [--json]` — checks every file installed by `sync.mjs`: the shared files, then each agent. Exit `1` on drift or cap breach.
- ⚡ `pharos doctor [dir] [--agent …] [--scan-library] [--json]` — probes `ant`, `rustc`, `cargo`, `git`, `python`, `firefox`, `gh`, `tesla`; checks Git noreply email privacy, MCP server paths for Antigravity and Claude Code (never reads `env` values), and `.venv` health.
- ⚡ `pharos tokens [workspace] [--agent …] [--top 10] [--json]` — what each agent loads into every conversation: rules, workspace instructions, skill and command descriptions, plus Antigravity's MCP tool names, cached schemas and brain disk use.
