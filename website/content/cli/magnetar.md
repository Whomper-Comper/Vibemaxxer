---
title: Magnetar
subtitle: Waits until something is ready, shows running programs and ports, checks open files and frees disk space.
category: Commands
icon: activity
---

Plain text is the default and written for reading. Add `--json` when a script parses the result.

## Wait Until Ready

Use `wait` instead of sleep loops. It prints one line.

- ⚡ `magnetar wait port <port> [--gone]` waits until something listens on the port, or until it is free with `--gone`
- ⚡ `magnetar wait url <address> [--text <text>]` waits until the address answers below HTTP 400 (and contains the text)
- ⚡ `magnetar wait log <file> <text> [--fail <text>]` waits until the text appears; `--fail` ends early as failed
- ⚡ `magnetar wait file <path> [--gone]` waits until the file or folder exists, or is gone with `--gone`
- ⚡ `magnetar wait exit <pid or program name>` waits until the program has ended

`--timeout <110>` sets the time limit in seconds (default `110`). Exit codes: `0` ready, `1` failed, `2` wrong usage, `3` timed out.

## Running Programs

- ⚡ `magnetar ps` lists programs running from project folders, grouped by project
- ⚡ `magnetar ps <project>` lists programs for one project (by library id, name or folder)
- ⚡ `magnetar ps <project> --stop [--dry-run]` stops a project's programs while leaving agents, editors, terminals and Windows alone

## Ports

- ⚡ `magnetar ports list [--port <n>] [--project <text>] [--all]` lists listening TCP ports matched to `library.json`; `--all` also lists the ports of Windows itself
- ⚡ `magnetar ports check <port>...` exits `0` if all ports are free, `1` if any are busy
- ⚡ `magnetar ports kill --port <n> | --pid <n> [--no-tree] [--dry-run]` stops the owning process and its child tree (unless `--no-tree`); blocks Windows system PIDs (`0`, `4`, `svchost.exe`, `explorer.exe`, `lsass.exe`, etc.) and its own PID

## Who Has This Open?

- ⚡ `magnetar locks <path>` names the programs holding a file or folder open, including anything inside it. Exit `0` if nothing holds it, `1` if something does. It closes nothing.

## Disk Cleanup

- ⚡ `magnetar audit [--scope repo|gemini|caches|all] [--repo <dir>] [--active-conv <id>]` inspects Tier 1 (build intermediates, logs, dev caches) and Tier 2 (older agent data, Cargo cache, shader caches). Read-only.
- ⚡ `magnetar clean [same options] <categories> [--dry-run]` removes only the categories you select: `--tier1` (`--builds`, `--logs`, `--caches`), `--gemini-media`, `--gemini-scratch`, `--gemini-backups`, `--cargo-cache`, `--shader-cache`. It deletes nothing without a category.

::: danger Hard Protections
Magnetar skips NTFS junctions and symlinks, always keeps `target/release/*.exe` and `*.dll` (verifying they survive), and protects `.git/`, `.env`, `access-policy.toml`, active chats, `.md` and `.jsonl` files, `conversations/`, `config/`, `AGENTS.md`, `mcp/` and `bin/`.
:::
