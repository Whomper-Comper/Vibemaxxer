---
name: ant-js
description: >-
  JS/TS with the ANT runtime (antjs.org): commands, packages, built-in modules,
  Windows pitfalls.
---

# JavaScript and TypeScript with ANT

- `ant` not found: use `%USERPROFILE%\.ant\bin\ant.exe`.
- Never switch to `node`, `npm`, `npx`, `bun`, `deno` or Apache Ant on your own. If ANT really cannot do something, report the error, finish the work that does not depend on it, and ask.

| Task | Command |
| :--- | :--- |
| Run, watch, hot reload | `ant app.ts`, `ant -w app.ts`, `ant --hot app.ts` (TypeScript runs directly, types are not checked) |
| New project, install | `ant init`, `ant install` (lockfile `ant.lock`; `--frozen-lockfile`, `--production`, `--verify`) |
| Add, remove | `ant add <pkg>` (`-D` dev, `-O` optional, `-E` exact, `-g` global), `ant remove <pkg>`; `npm:<pkg>` or `land:<pkg>` picks the registry |
| Scripts, tools | `ant run <script>`, `ant x --ant [-p <pkg>] <command>` (`--ant` runs Node tools on ANT) |
| Allow install scripts | `ant trust <pkg>` or `--all` |
| EXE | `ant compile entry.ts -o out.exe`, only when the user asked for an EXE |

All options: `ant --help`, `ant install --help`. Globals and built-in modules: [references/ant-reference.md](./references/ant-reference.md).

## Patterns

- Server: `export default { port: 3000, hostname: "127.0.0.1", fetch(req) { return new Response("ok"); } }` in `server.ts`, then `ant server.ts`. Without `hostname`, other computers can reach it. Exporting a Hono app or calling `Ant.serve(...)` also works.
- Shell: `import { $ } from "ant:shell"`, then ``await $`git status`.text()``. Isolation: `import { Isolate } from "ant:isolate"`.
- Prefer Web APIs (`fetch`, streams, `Temporal`, `crypto`) and built-in modules to packages.

## Pitfalls (checked with ANT 18.1 on Windows)

1. There is no `node:test` or `ant:test`. Write tests as plain scripts with `node:assert/strict` and run each file: `ant tests/x_test.mjs`.
2. `fileURLToPath` returns `/C:/...` and `pathToFileURL` an unusable address. Use `import.meta.filename` and `import.meta.dirname`; `import()` takes plain paths.
3. `fs.renameSync` fails with `EEXIST` if the target exists. `await fs.promises.rename(from, to)` replaces it.
4. Names with accents or other non-ASCII letters: reading, writing and listing work, but `existsSync`, `statSync`, `mkdirSync`, `copyFileSync`, `renameSync`, `unlinkSync` and `import()` miss them or create a garbled name.
5. After a long `spawnSync`, `AbortSignal.timeout()` fires at once. Await one `setTimeout` first.
6. Windows PowerShell 5.1 drops the double quotes inside `ant -e '...'`. Put anything longer than a line in a file.
7. Importing `ant:internal/pkg` starts the package manager.
