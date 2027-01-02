---
title: Chompzilla
subtitle: Checks a server, its logs and its SQLite databases without showing addresses or passwords.
category: Commands
icon: database
---

Chompzilla runs short, masked SSH commands and read-only SQLite queries. Plain text is the default and shortened for reading; add `--full` to skip shortening.

## Commands

- ⚡ `chompzilla status` shows load, memory, disk and services that run or failed
- ⚡ `chompzilla logs <service> [--lines 60] [--grep <text>] [--since "1 hour ago"]` shows the newest log lines for a systemd service, PM2 app or Docker container
- ⚡ `chompzilla run "<command>"` runs a command on the server; `-` reads a script from standard input
- ⚡ `chompzilla db <file> ["<SELECT ...>"] [--limit 30]` inspects a local SQLite database
- ⚡ `chompzilla db server:/path/on/server.db ["<SELECT ...>"] [--limit 30]` inspects a SQLite database on the server

Without a SQL query, `db` lists tables, views, columns and row counts.

Common flags:

| Flag | What it does |
| --- | --- |
| `--project <folder>` | Whose `.env` describes the server (default: current folder) |
| `--timeout <100>` | Time limit in seconds (default `100`) |
| `--full` | Skip shortening the output |

## Server Settings

Chompzilla reads the server settings from `.env` in the project folder (`--project`, or the current folder):

- `DEPLOY_HOST`, `DEPLOY_USER`, `DEPLOY_PORT`, `DEPLOY_SSH_KEY_PATH`
- or `SSH_HOST`, `SSH_USER`, `SSH_PORT`, `SSH_KEY_PATH`

If the project `.env` does not define them, it falls back to the `.env` in the Vibemaxxer repository.

## Privacy and Read-Only Safety

- The server address, user name and key path never appear in the output. Passwords and tokens are masked.
- `db` is strictly read-only. If a WAL-mode local database has no `-wal` file, it is opened as immutable so nothing is left behind on disk.
- `run` is the only command that can change something on the server.

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Fine |
| `1` | Failed |
| `2` | Wrong usage or missing settings |
| `3` | Timed out |
| `255` | Could not connect to the server |

`chompzilla run` passes on the exit code of the command it ran.
