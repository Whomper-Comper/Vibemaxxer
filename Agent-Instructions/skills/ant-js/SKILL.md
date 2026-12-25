---
name: ant-js
description: >-
  ANT JS/TS runtime (antjs.org) workflows, CLI, packages, APIs & Windows pitfalls.
  Use when creating, running, debugging, testing, or managing JS/TS with ANT.
---

# ANT JavaScript & TypeScript Runtime

## 1. Binary & Fallback (Windows)
- Check `ant --version`; fallback path if `PATH` is stale: `%USERPROFILE%\.ant\bin\ant.exe`.
- Never silently substitute `node`, `npm`, `npx`, `bun`, `deno`, or Apache Ant. If blocked by a genuine ANT incompatibility, report the error, finish independent work, and ask before switching.

## 2. Core Commands

| Task | Command | Notes |
| :--- | :--- | :--- |
| Run / watch / hot | `ant app.ts` / `ant -w app.ts` / `ant --hot app.ts` | Native TS (no `tsc`/Babel) |
| Init & install | `ant init` / `ant install` (`ant i`) | Lockfile: `ant.lock` (`--frozen-lockfile`, `--production`, `--verify`) |
| Add / remove | `ant add <pkg> [-D\|-O\|-E\|-g]` / `ant remove <pkg>` | Prefixes: `land:<pkg>` or `npm:<pkg>` |
| Scripts & bins | `ant run <script>` (or `ant <script>`) / `ant x --ant [-p <pkg>] <cmd>` | `--ant` runs Node-shebang CLIs on ANT |
| Lifecycle / sandbox | `ant trust <pkg\|--all>` / `ant sandbox -m host:guest -t 5000 app.ts` | Isolated VM mounts & timeout |
| Compile EXE | `ant compile entry.ts -o out.exe` | **BLOCKED by Rule 3 unless explicitly requested** |

## 3. Fast Patterns
- **HTTP server**: Export default Web `fetch` handler (`export default { fetch(req) { return new Response("ok"); } }`) or Hono app, run `ant server.ts`, or use `Ant.serve(...)`.
- **Shell & isolation**: `import { $ } from "ant:shell";` | `import { Isolate } from "ant:isolate";` | `import { Sandbox } from "ant:sandbox";`.
- **APIs**: Prefer Web/WinterTC globals (`fetch`, `Streams`, `Temporal`, `WebSocket`, `crypto`, `URL`) and verified `ant:*`/`node:*` built-ins.

## 4. Verified Pitfalls (Windows / ANT 18.1)
1. **No `node:test`/`ant:test`** (`node:sqlite` exists since 18.x): Use `node:assert/strict` in test scripts (`ant tests/run.mjs`) or an ANT-compatible runner.
2. **PS 5.1 `-e` quoting**: Write `.mjs`/`.ts` files instead of complex multiline `ant -e "..."` strings.
3. **Never import `ant:internal/pkg`**: Immediately invokes the CLI package manager.
4. **`spawnSync` ignores `options.cwd` before 18.x**: Always pass explicit target paths (`git -C <dir>`, `--repo <dir>`).
5. **File URLs are broken**: `fileURLToPath(import.meta.url)` gives `/C:/...` and `pathToFileURL` gives an unusable URL. Use `import.meta.filename`, and relative specifiers for dynamic imports.
6. **`fs.renameSync` fails with `EEXIST` if the target exists**: write the target directly or remove it first.
7. **Rule 3**: Never run `ant compile` during routine dev/tests.

## 5. Full Reference
Read [references/ant-reference.md](./references/ant-reference.md) for all flags, `Ant.*` globals, and verified `ant:*`/`node:*` modules.
