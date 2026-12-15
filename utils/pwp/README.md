# PwP — Ports & Processes Watcher

Native Win32 pure-Rust listening TCP port watcher, `library.json` project matcher, and safe process-tree terminator (zero PowerShell or `netstat` spawning).

## Commands

```powershell
# List all active listening TCP ports matched against Downloads\Antigravity\library.json
cargo run --quiet --manifest-path .\utils\pwp\Cargo.toml -- list --json

# Check whether dev server ports are free (exit 0 = free, exit 1 = busy)
cargo run --quiet --manifest-path .\utils\pwp\Cargo.toml -- check 3000 5173 3141 --json

# Preview process tree owning a port before stopping it
cargo run --quiet --manifest-path .\utils\pwp\Cargo.toml -- kill --port 3000 --dry-run --json

# Stop owning process + descendant tree safely
cargo run --quiet --manifest-path .\utils\pwp\Cargo.toml -- kill --port 3000 --json
```

## Safety Guarantees

- Uses native Win32 `GetExtendedTcpTable` + `CreateToolhelp32Snapshot` + `QueryFullProcessImageNameW` (~10ms).
- Hard-blocks terminating PID `0`, PID `4`, `pwp.exe` itself, and critical Windows processes (`csrss.exe`, `smss.exe`, `wininit.exe`, `winlogon.exe`, `services.exe`, `lsass.exe`, `svchost.exe`, `explorer.exe`, `dwm.exe`).

## Verification

```powershell
cargo clippy --manifest-path .\utils\pwp\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path .\utils\pwp\Cargo.toml
```
