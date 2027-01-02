# ANT Reference

Checked with ANT 18.1 on Windows. ANT describes its own options, always for the installed version: `ant --help` (runtime), `ant install --help` (the whole package manager, with registries, workspaces and settings), `ant compile --help`. This page lists what they leave out.

## Files

Under `%USERPROFILE%\.ant\`: `bin` (ANT and global commands), `store` (downloaded packages), `pkg\global` (global packages), `pkg\config` (settings, changed with `ant config set <key> <value>`).

## The `Ant` object

`version`, `channel`, `revision`, `target`, `buildDate`, `host`, `serve`, `cron`, `match`, `signal`, `sleep`, `msleep`, `usleep`, `queueNextTick`, `stats`, `inspect`, `highlight`, `typeof`, `raw`, `suppressReporting`.

## Globals

The usual Web and Node globals exist, also in ES modules: `fetch`, `WebSocket`, `EventSource`, `Worker`, `BroadcastChannel`, streams, `CompressionStream`, `localStorage`, `sessionStorage`, `Temporal`, `Observable`, `WebAssembly`, `Buffer`, `process`, `__dirname`, `__filename`. Missing: `URLPattern`, `caches`, and `require` in ES modules (`.cjs` files have it).

## Modules

- **`ant:shell`**: `$`, `ShellError`, `ShellOutput`, `ShellPromise`.
- **`ant:ffi`** (native libraries): `dlopen`, `alloc`, `pointer`, `callback`, `suffix`, `FFIType`.
- **`ant:isolate`** (separate heaps with a `memoryLimit`): `Isolate`, `Context`, `Script`, `Reference`, `Callback`, `ExternalCopy`, `copy`.
- **Node modules**, with or without `node:`: `assert`, `assert/strict`, `async_hooks`, `buffer`, `child_process`, `console`, `constants`, `crypto`, `diagnostics_channel`, `dns`, `dns/promises`, `domain`, `events`, `fs`, `fs/promises`, `http`, `http2`, `https`, `module`, `net`, `os`, `path`, `path/posix`, `path/win32`, `perf_hooks`, `process`, `querystring`, `readline`, `readline/promises`, `sqlite`, `stream`, `stream/promises`, `stream/web`, `string_decoder`, `timers`, `timers/promises`, `tls`, `tty`, `url`, `util`, `util/types`, `v8`, `vm`, `worker_threads`, `zlib`.
- **Missing**: `node:test`, `cluster`, `dgram`, `inspector`, `punycode`, `repl`, `sea`, `stream/consumers`, `sys`, `trace_events`, `wasi`, `ant:test`, `ant:sqlite` (use `node:sqlite`). `ant sandbox`, `ant:sandbox` and `ant:rpc` existed in 17.0 and are gone.
- **Never import `ant:internal/pkg`**: it is the package manager and runs at once.
