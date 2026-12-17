---
name: ssh-remote-ops
description: >-
  [WIP] Non-interactive SSH, SCP file transfer, remote Linux ops, and service
  deployment from Windows PowerShell 5.1.
---

# Remote Server SSH & Deployment Ops `[WIP]`

> **Work In Progress:** This skill currently covers non-interactive OpenSSH workflows from Windows PowerShell 5.1 to Linux (`systemd` / `pm2`). Containerized (`docker compose`), reverse-proxy (`nginx` / `caddy`), and SSH-agent/alias templates will be added later.

## 1. Secrets & Destructive-Action Guardrails
- **Never print, log, or commit** SSH private key contents, server tokens, passwords, or remote `.env` values.
- Inspect remote `.env` files safely with masked values:
  ```bash
  sed -E 's/=.*/=***/' "$APP_DIR/.env"
  ```
- **Confirm with the user** before destructive remote ops: `rm -rf` on live dirs, stopping/deleting active services, overwriting `.env` or `*.db`, rebooting, or replacing whatever currently owns a public port.

## 2. Non-Interactive SSH from Windows PowerShell 5.1
Read connection details from the active project's `.env`, `%USERPROFILE%\Downloads\Vibecode-QOL\.env` (`SSH_HOST`, `SSH_PORT`, `SSH_USER`, `SSH_KEY_PATH`, `SSH_CONFIG_JSON`), or a local gitignored config file — never print their values. Base64-encode multiline Bash scripts locally so PowerShell 5.1 quoting never breaks remote Bash syntax:

```powershell
$script = @'
set -euo pipefail
echo "Connected as $(whoami)@$(hostname) ($(uname -m))"
uname -a
df -h /
'@

$b64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($script))
ssh -i "<KEY_PATH>" -p 22 `
  -o StrictHostKeyChecking=accept-new `
  -o BatchMode=yes `
  -o ConnectTimeout=30 `
  -o ConnectionAttempts=1 `
  -o ServerAliveInterval=20 `
  -o ServerAliveCountMax=9 `
  -T "<USER>@<HOST>" "bash -lc 'echo $b64 | base64 -d | bash'"
```

- Bump `ServerAliveCountMax` (e.g., `30`) and use a generous command timeout for long remote builds or package installs.
- Quick one-liner: `ssh -i "<KEY_PATH>" -p 22 -o StrictHostKeyChecking=accept-new -o BatchMode=yes -o ConnectTimeout=30 -T "<USER>@<HOST>" "echo SSH_OK && hostname"`.

## 3. Pre-Flight Server Inspection
Before uploading or starting anything, inspect the remote environment in one SSH call:

```bash
echo "--- ARCH & OS ---"; uname -m; cat /etc/os-release | head -n 4
echo "--- PORTS ---"; sudo ss -tlnp 'sport = :80' 2>/dev/null || ss -tlnp
echo "--- SERVICES ---"; systemctl list-units --type=service --state=running --no-pager | head -n 20
command -v pm2 >/dev/null 2>&1 && pm2 list || true
echo "--- FIREWALL ---"; sudo firewall-cmd --list-services --list-ports 2>/dev/null || sudo ufw status 2>/dev/null || true
echo "--- DISK ---"; df -h /
```

If the target port is already bound, identify the owning PID/process (`ps -fp <PID>`) and ask the user before stopping or replacing it.

## 4. File Transfer (`tar` + `scp`) & Line-Ending Hygiene
1. Pack source locally, excluding build artifacts, dependencies, VCS metadata, and local secrets:
   ```powershell
   $tarPath = Join-Path $env:TEMP 'app-src.tar.gz'
   if (Test-Path $tarPath) { Remove-Item $tarPath -Force }
   tar -czf $tarPath --exclude=target --exclude=node_modules --exclude=.venv --exclude=.git --exclude=.env .
   if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
   # Note: scp uses uppercase -P for port (ssh uses lowercase -p)
   scp -i "<KEY_PATH>" -P 22 -o StrictHostKeyChecking=accept-new -o BatchMode=yes -o ConnectTimeout=30 `
     $tarPath "<USER>@<HOST>:/tmp/app-src.tar.gz"
   Remove-Item $tarPath -Force -ErrorAction SilentlyContinue
   ```
2. Extract on the server into `<REMOTE_DIR>` (preserving any existing `target/` build cache for incremental builds) and strip Windows CRLF from shell scripts and `systemd` unit files:
   ```bash
   mkdir -p "<REMOTE_DIR>"
   tar -xzf /tmp/app-src.tar.gz -C "<REMOTE_DIR>"
   rm -f /tmp/app-src.tar.gz
   sed -i 's/\r$//' "<REMOTE_DIR>"/deploy/*.sh "<REMOTE_DIR>"/deploy/*.service 2>/dev/null || true
   ```

## 5. Build Strategy: Native Server Build vs. Local Cross-Compile
Check whether local OS/CPU architecture differs from the remote server (e.g., local Windows `x86_64` vs. remote Linux `x86_64` or `aarch64`):

| Approach | Best For | Tradeoffs |
| :--- | :--- | :--- |
| **Native Server Build** *(default)* | Routine incremental updates & matching server glibc/OpenSSL | First build installs toolchain & crates; subsequent updates reuse cached `target/` (~3–10 s) with zero ABI mismatch |
| **Local Cross-Compile** | Tiny/low-RAM VMs or servers without a compiler toolchain | Requires cross-linker locally (e.g., Rust `zig` + `cargo-zigbuild --target <arch>-unknown-linux-gnu.<glibc>`, or Go `GOOS=linux GOARCH=<arch>`); upload binary + assets via `scp` |

## 6. Service Launch & Verification
- For `systemd` services binding privileged ports (`80`/`443`) without root, use `AmbientCapabilities=CAP_NET_BIND_SERVICE` in the `.service` unit or reverse-proxy behind Nginx/Caddy.
- Verify both locally on the server and externally:
  ```bash
  sudo systemctl status <service> --no-pager
  curl -fsS http://127.0.0.1:<port>/health
  ```
  ```powershell
  Invoke-WebRequest -Uri 'http://<HOST>:<port>/health' -UseBasicParsing -TimeoutSec 10
  ```

## 7. WIP Roadmap
- [ ] Add `docker compose` remote deploy & log tailing patterns
- [ ] Add `nginx` / `caddy` reverse-proxy & TLS verification snippets
- [ ] Add `~/.ssh/config` host-alias & `ProxyJump` / bastion patterns
