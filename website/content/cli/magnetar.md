---
title: Magnetar
subtitle: Parallel junction-safe surgical disk cleaner & native Win32 listening-port / process-tree ops.
category: CLIs
icon: trash-2
---

Crate: `utils/magnetar/` (Rust 2024 + `rayon` + Win32).

## Disk Audit & Surgical Clean

- ⚡ `magnetar audit [--scope repo|gemini|caches|all] [--repo <dir>] [--active-conv <id>] [--json]` — read-only audit of Tier 1 (surgical Rust `target/debug` + release intermediates, framework caches, untracked logs, pip/uv/npm/CrashDumps) and Tier 2 (`~/.gemini` old chat media/scratch/backups, Cargo cache, GPU shader caches).
- ⚡ `magnetar clean [--tier1|--builds|--logs|--caches|--gemini-media|--gemini-scratch|--gemini-backups|--cargo-cache|--shader-cache] [--dry-run|-n] [--json]` — refuses to delete unless explicit category flags are passed; verifies every `target/release/*.exe` and `*.dll` survives with size `> 0`.

::: danger Hard Protections
Magnetar skips all NTFS junctions (`0x0400`) and hard-protects `.git/`, `.env`, `access-policy.toml`, active conversation, `.md`, `.jsonl`, `conversations/`, `config/`, `AGENTS.md`, `mcp/`, and `bin/`.
:::

## Who Has This Open?

- ⚡ `magnetar locks <path> [--json]` — names the programs holding a file or folder open, including anything inside it. Useful when Windows says a folder cannot be moved or deleted. Exit `0` if nothing holds it, `1` if something does. It closes nothing.

## Win32 Port & Process Ops

- ⚡ `magnetar ports list [--port N] [--project <substr>] [--json]` — native Win32 TCP v4/v6 listener table matched to `library.json` (~10ms, zero PowerShell overhead).
- ⚡ `magnetar ports check <port...> [--json]` — exit `0` if all ports are free, `1` if any port is busy.
- ⚡ `magnetar ports kill (--port N | --pid P) [--no-tree] [--dry-run|-n] [--json]` — kills descendant tree leaves-first; hard-blocks system PIDs (`0`, `4`, `svchost.exe`, `explorer.exe`, `lsass.exe`, etc.) and its own PID.
