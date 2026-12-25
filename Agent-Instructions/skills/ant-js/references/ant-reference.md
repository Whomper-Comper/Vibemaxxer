# ANT Runtime Complete Reference (Verified on Windows)

Captured directly against the installed Windows binary:
- **Path**: `%USERPROFILE%\.ant\bin\ant.exe`
- **Version verified**: `17.0.3089e98e.0` (`canary`, target `x86_64-unknown-windows-gnu`, engine `Ant Silver` + `libuv 1.53.0` + `llhttp 9.3.1` + `simdjson 0.12.0` + `pcre2 10.47` + `libffi 3.5.2` + `lmdb 0.9.33` + `boringssl` + `wamr`, `napi 10`, Node-compat target `26.8.1`).

---

## 1. Runtime CLI Flags (`ant [module.js|ts] [...flags]`)

If no file is given, `ant` starts an interactive REPL.

| Flag | Purpose |
| :--- | :--- |
| `-e, --eval=<script>` | Evaluate inline JS (avoid multiline/complex quotes in PowerShell 5.1; use a file instead) |
| `--repl=<script>` | Evaluate script, then enter REPL |
| `--input-type=<type>` | Force string input parsing as `module` or `commonjs` |
| `-p, --print` | Evaluate script and print result |
| `-r, --preload=<file>` | Import a module before the entry point (repeatable) |
| `-w, --watch` | Restart in a fresh isolate when any imported file changes |
| `--hot` | Reload changed modules in place, keeping global state and live servers |
| `--no-clear-screen` | Preserve terminal output during `--watch` / `--hot` restarts |
| `--web-compat` | Browser-compatible mode (`location`, relative URLs, browser package resolution) |
| `--location=<href>` | Set `globalThis.location` and base URL for relative `fetch()` |
| `--localstorage-file=<path>` | Persist `localStorage` to a local file |
| `--jitless` | Run strictly in interpreter mode without native JIT compilation |
| `--cage-size=<GiB>` | Shared pointer cage reservation across isolates (default `32`) |
| `-v, --version` | Display version banner and exit (`--version-raw`, `--version-channel`) |
| `-V, --verbose` | Verbose diagnostic output |
| `--no-color` | Disable ANSI colors |

---

## 2. Package Manager CLI (`ant <command>`)

Lockfile: `ant.lock` | Global store: `%USERPROFILE%\.ant\store` | Global pkgs: `%USERPROFILE%\.ant\pkg\global` | Global bins: `%USERPROFILE%\.ant\bin` | Config file: `%USERPROFILE%\.ant\pkg\config`.

### Commands & Aliases
- `ant init` — create `package.json`
- `ant install [--production] [--frozen-lockfile] [--verify]` (alias: `ant i`)
- `ant add <spec>... [-D | -O] [-E] [-g] [-w <workspace>]` (alias: `ant a`)
- `ant remove <name>... [-g] [-w <workspace>]` (alias: `ant rm`)
- `ant update [<name>...]` (alias: `ant up`)
- `ant run [<script> [args...]]` or `ant <script> [args...]`
- `ant x [--ant] [-p <spec>...] <command> [args...]` (alias: `ant exec`)
- `ant x [-p <spec>...] -c '<command line>'`
- `ant trust [<name>... | --all]` — approve and run pending package lifecycle scripts
- `ant why <name>` — show dependency chain for an installed package
- `ant info <spec>` — fetch package metadata from registry
- `ant ls [-g]` — list installed local or global packages
- `ant cache info | prune` — inspect or prune package cache
- `ant config get <key>` / `ant config set <key> <value>`
- `ant create <template | org/repo> [dest] [args...]` — scaffold from a template
- `ant login` / `ant publish` — authenticate with and publish to `ants.land`
- `ant upgrade [--canary | --stable]` — self-update ANT binary

### Registry Sources & Options
- `land:<spec>` -> `https://npm.ants.land`
- `npm:<spec>` -> `https://registry.npmjs.org`
- Unprefixed packages use `install.defaultRegistry` (`land | npm`), falling back to npm when `install.missingPackageFallback` is `npm`.
- Useful flags: `-D/--dev`, `-O/--optional`, `-E/--exact`, `-g/--global`, `-a/--all` (trust), `--ant` (force `ant x` Node scripts to execute on ANT), `-w/--workspace`, `--offline`, `--prefer-offline`, `--registry <url>`, `--store <dir>`, `--json`, `-s/--silent`, `--verbose`.
- Config keys: `install.defaultRegistry` (`land | npm`), `install.missingPackageFallback` (`none | npm`), `install.store` (`global | project`), `install.sharedLeaves` (`on | off`).

---

## 3. Sandbox & Standalone Compile

### `ant sandbox [...flags] [-e source | module.js] [...args]`
Runs JS/TS inside an isolated VM:
- `-m, --mount=host:guest` — mount host path read-only
- `-w, --write=host:guest` — mount host path writable
- `-f, --forward=port|host:guest` — forward ports
- `--allow-host[=ports]` — allow host loopback (all or comma list)
- `--allow-lan` — allow private/link-local/multicast networks
- `-t, --timeout-ms=ms` — limit execution time
- `-b, --boot-timeout-ms=ms` (alias `-r/--request-timeout-ms`) — limit boot/startup time

### `ant compile [flags] <entry>` (**GATED BY RULE 3 — EXPLICIT EXE REQUEST ONLY**)
Bundles entry script + imports into a standalone executable:
- `-o, --outfile=<path>` — output binary path
- `--runtime=<path>` — local `ant-runtime` binary path
- `--root=<dir>` — pack root for embedded module paths
- `--no-cache` — force fresh runtime download

---

## 4. Built-in Globals & Modules (Verified)

### `Ant` Global Object
Properties present on `globalThis.Ant`:
`version`, `channel`, `target`, `revision`, `buildDate`, `host`, `serve`, `cron`, `match`, `signal`, `sleep`, `msleep`, `usleep`, `stats`, `inspect`, `highlight`, `typeof`, `suppressReporting`, `unsafe`, `raw`.

### Web / WinterTC Globals
`fetch`, `Request`, `Response`, `Headers`, `URL`, `URLSearchParams`, `WebSocket`, `EventSource`, `ReadableStream`, `WritableStream`, `TransformStream`, `TextEncoder`, `TextDecoder`, `TextEncoderStream`, `TextDecoderStream`, `CompressionStream`, `DecompressionStream`, `Blob`, `File`, `FormData`, `crypto`, `structuredClone`, `AbortController`, `AbortSignal`, `Event`, `CustomEvent`, `EventTarget`, `Worker`, `MessageChannel`, `MessagePort`, `BroadcastChannel`, `performance`, `localStorage`, `sessionStorage`, `navigator`, `Temporal`, `WebAssembly`, `Buffer`, `process`, `console`, `Observable`, `queueMicrotask`, `setTimeout`, `setInterval`, `setImmediate`, `btoa`, `atob`, `__dirname`, `__filename`.

### Ant-Exclusive Built-in Modules
- **`ant:shell`**: `$`, `default` — shell template execution (`await $\`cmd\`.text()`).
- **`ant:ffi`**: `dlopen`, `alloc`, `pointer`, `callback`, `suffix`, `FFIType`, `default` — native shared library bindings via `libffi`.
- **`ant:isolate`**: `Isolate`, `Context`, `Script`, `Reference`, `Callback`, `ExternalCopy`, `copy`, `default` — isolated sub-heaps with custom `memoryLimit`.
- **`ant:sandbox`**: `Sandbox`, `parentPort`, `default` — programmatic sandboxed VM control.
- **`ant:rpc`**: `RpcServer`, `RpcClient`, `default` — lightweight RPC primitives.

### Verified Node-Compatible Built-ins (`node:*`, bare, and most `ant:*` aliases)
`assert`, `assert/strict`, `async_hooks`, `buffer`, `child_process`, `console`, `constants`, `crypto`, `diagnostics_channel`, `dns`, `dns/promises`, `domain`, `events`, `fs`, `fs/promises`, `http`, `http2`, `https`, `module`, `net`, `os`, `path`, `path/posix`, `path/win32`, `perf_hooks`, `process`, `querystring`, `readline`, `readline/promises`, `stream`, `stream/promises`, `stream/web`, `string_decoder`, `timers`, `timers/promises`, `tls`, `tty`, `url`, `util`, `util/types`, `v8`, `vm`, `worker_threads`, `zlib`.

### Verified Missing Built-ins (Do NOT Import)
- `node:test`, `ant:test` — **not implemented** (checked on 18.1).
- `ant:sqlite` — **not implemented**; `node:sqlite` exists since 18.x (checked on 18.1).
- `ant:internal/pkg` — **internal CLI entrypoint**; importing it executes the CLI parser.
