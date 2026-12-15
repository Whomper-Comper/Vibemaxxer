---
name: ant-js
description: >-
  Complete workflow, CLI, package manager, built-in APIs, and Windows pitfalls
  for the ANT JavaScript/TypeScript runtime (antjs.org). Activate whenever
  creating, running, debugging, testing, or managing packages in a JS/TS project
  or script using ANT.
---

# ANT JavaScript & TypeScript Runtime Skill

Use this skill whenever working with JavaScript or TypeScript under the ANT runtime (`antjs.org`).

## 1. Binary & Path Check (Windows)

- Run `ant --version` first.
- If `ant` is not recognized in the current shell session, invoke `%USERPROFILE%\.ant\bin\ant.exe` directly.
- Never silently substitute `node`, `npm`, `npx`, `bun`, `deno`, or Apache Ant. If a dependency or tool genuinely fails on ANT, report the exact error, finish independent work, and ask before using another runtime.

## 2. Core Workflows

| Task | Command | Notes |
| :--- | :--- | :--- |
| Run JS / TS file | `ant app.ts` | Native TypeScript execution (no `tsc` or Babel step) |
| Watch mode | `ant -w app.ts` | Restarts in a fresh isolate on imported file changes |
| Hot reload | `ant --hot app.ts` | Reloads changed modules in place, keeping state/servers |
| Init project | `ant init` | Creates a new `package.json` |
| Install deps | `ant install` (`ant i`) | Uses `ant.lock` (`--frozen-lockfile`, `--production`, `--verify`) |
| Add / remove deps | `ant add <pkg> [-D\|-O\|-E\|-g]` / `ant remove <pkg>` | Registry prefixes: `land:<pkg>` (ants.land) or `npm:<pkg>` |
| Run package script | `ant run <script>` or `ant <script>` | Runs scripts from `package.json` |
| Run CLI binary | `ant x --ant [-p <pkg>] <cmd>` | Like `npx`; `--ant` runs Node-shebang scripts with ANT |
| Lifecycle scripts | `ant trust <pkg>` or `ant trust --all` | Packages with postinstall scripts wait until trusted |
| Sandboxed exec | `ant sandbox -m host:guest -t 5000 app.ts` | Isolated VM with explicit FS mounts, port forwarding & timeout |
| Compile binary | `ant compile entry.ts -o out.exe` | **BLOCKED by Rule 3 unless user explicitly asks for an EXE build** |

## 3. Fast Patterns

- **Zero-config HTTP server**: Export a default Web `fetch` handler (`export default { fetch(req) { return new Response("ok"); } }`) or a framework app like Hono (`export default app`), then run `ant server.ts`. Alternatively use `Ant.serve(...)`.
- **Shell scripting**: `import { $ } from "ant:shell";` for bash-like template commands (`await $\`git status\`.text()`).
- **Isolated execution**: `import { Isolate } from "ant:isolate";` for memory-capped sub-heaps or `import { Sandbox } from "ant:sandbox";` for VM boundaries.
- **Standard APIs**: Prefer WinterTC/Web globals (`fetch`, `Request`, `Response`, `Headers`, `WebSocket`, `EventSource`, `Streams`, `Temporal`, `URL`, `crypto`, `localStorage`) and verified `node:*` / `ant:*` built-ins.

## 4. Verified Pitfalls (Windows / ANT 17.0)

1. **No `node:test` or `node:sqlite`**: Neither `node:test`/`ant:test` nor `node:sqlite`/`ant:sqlite` is built into ANT `17.0`. For lightweight unit tests, use `node:assert/strict` in a test runner script (`ant tests/run.ts`) or an ANT-compatible test runner.
2. **PowerShell 5.1 `-e` quoting**: Windows PowerShell 5.1 strips/mangles quotes inside multiline `ant -e "..."` strings. Write a `.mjs` or `.ts` file and execute `ant path/to/file.mjs` instead of complex inline `-e` snippets.
3. **Never import `ant:internal/pkg`**: Importing `ant:internal/pkg` triggers the CLI package manager immediately.
4. **`spawnSync` ignores `options.cwd` on Windows**: Always pass explicit target paths to child CLIs (e.g., `git -C <dir> ...`, `--repo <dir>`) instead of relying on `spawnSync(..., { cwd })`.
5. **Rule 3 EXE gate**: Never run `ant compile` during normal development, tests, or verification.

## 5. Full Reference

For every CLI flag, package config key, `Ant.*` global property, and the complete verified `ant:*` / `node:*` module catalog, read [references/ant-reference.md](./references/ant-reference.md).
