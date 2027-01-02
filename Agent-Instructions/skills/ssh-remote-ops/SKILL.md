---
name: ssh-remote-ops
description: >-
  [WIP] Linux servers over SSH: status, logs, commands, uploads, deployment. Also SQLite
  queries, local or remote.
---

# Servers `[WIP]`

## 1. Limits

- Never print, log or commit private keys, tokens, passwords or the values in a server's `.env`. To look at such a file, hide the values: `sed -E 's/=.*/=***/' <dir>/.env`.
- Ask the user before anything destructive: `rm -rf` in live folders, stopping or deleting running services, overwriting `.env` or `*.db`, rebooting, or replacing whatever uses a public port.

## 2. Look and run: Chompzilla

```text
chompzilla status                        load, memory, disk, services that run or failed
chompzilla logs <service> [--lines 60] [--grep <text>] [--since "1 hour ago"]
chompzilla run "<command>"               `-` instead reads a script from standard input
chompzilla db <file> ["<SELECT ...>"]    read-only SQLite; without SQL: tables, columns, row counts
chompzilla db server:/path/app.db ["<SELECT ...>"]
```

- The server is described in the project's `.env` (`--project <folder>`, default: current folder) as `DEPLOY_HOST`, `DEPLOY_USER`, `DEPLOY_PORT`, `DEPLOY_SSH_KEY_PATH`, or `SSH_HOST`, `SSH_USER`, `SSH_PORT`, `SSH_KEY_PATH`; otherwise in `Vibecode-QOL\.env`. Never repeat those values in the chat.
- Long jobs such as builds and package installs: raise `--timeout <seconds>` (default 100) and your own tool's limit. `--full` turns off shortening.
- Not installed? `ant "$env:USERPROFILE\.vibemaxxer\scripts\chompzilla.mjs" ...`. Without it: `ssh -i <key> -p <port> -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=30 -T <user>@<host> "<command>"`, and longer scripts as Base64 (`echo <base64> | base64 -d | bash`), which PowerShell 5.1 cannot garble.

## 3. Before the first deployment

Send this with `chompzilla run -`:

```bash
uname -m; head -n 4 /etc/os-release
sudo -n ss -tlnp 2>/dev/null || ss -tlnp
command -v pm2 >/dev/null && pm2 list
sudo -n firewall-cmd --list-services --list-ports 2>/dev/null || sudo -n ufw status 2>/dev/null
```

If the port you need is taken, find its owner (`ps -fp <PID>`) and ask the user before stopping or replacing it.

## 4. Copy files

Pack and upload from the project folder, without build output, dependencies or secrets. This PowerShell reads the server from `.env` without showing it:

```powershell
$s = @{ PORT = 22 }; $sys = "$env:SystemRoot\System32"; $pack = "$env:TEMP\app-src.tar.gz"
Get-Content .env | ForEach-Object { if ($_ -match '^\s*(?:DEPLOY_SSH_|DEPLOY_|SSH_)(HOST|USER|PORT|KEY_PATH)\s*=\s*"?(.+?)"?\s*$') { $s[$Matches[1]] = [Environment]::ExpandEnvironmentVariables($Matches[2]) } }
& "$sys\tar.exe" -czf $pack --exclude=target --exclude=node_modules --exclude=.venv --exclude=.git '--exclude=.env*' .
if ($LASTEXITCODE -eq 0) { & "$sys\OpenSSH\scp.exe" -i $s.KEY_PATH -P $s.PORT -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=30 $pack "$($s.USER)@$($s.HOST):/tmp/app-src.tar.gz" }
Remove-Item $pack
```

Unpack with `chompzilla run -`. Keep an existing `target/` for faster builds, and remove Windows line endings from scripts and unit files:

```bash
mkdir -p <dir> && tar -xzf /tmp/app-src.tar.gz -C <dir> && rm /tmp/app-src.tar.gz
sed -i 's/\r$//' <dir>/deploy/*.sh <dir>/deploy/*.service 2>/dev/null || true
```

## 5. Where to build

- **On the server** (default): always fits its processor, glibc and OpenSSL. The first build is slow; later ones reuse `target/`.
- **On this computer**, for very small servers or ones without a compiler: Rust with `zig` and `cargo zigbuild --target <arch>-unknown-linux-gnu.<glibc>`, Go with `GOOS=linux GOARCH=<arch>`. Take `<arch>` from `uname -m`, then upload the program and its assets.

## 6. Start and check

- A `systemd` service needs `AmbientCapabilities=CAP_NET_BIND_SERVICE` in its unit file to use port 80 or 443 without root, or a reverse proxy (nginx, Caddy) in front.
- On the server: `chompzilla run "systemctl status <service> --no-pager; curl -fsS http://127.0.0.1:<port>/health"`.
- From outside: `magnetar wait url https://app.example.com/health`.

Not covered yet: `docker compose`, nginx and Caddy setup with TLS, `~/.ssh/config` aliases and jump hosts.
