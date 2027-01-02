# Action: Organize & Declutter a Project

> **Summary:** Reorganize one messy project with a clear layout, keeping Git history and imports working

Prompts to copy are in [README.md](./README.md).

## Agent Playbook

Look, show a before → after plan, then move only what was approved. If the user asked only for docs or only for leftover files, do just that part and move no source.

### 1. Limits

- **The user's work**: read `AGENTS.md`, `README.md`, `HANDOFF.md` and `git status --short` first. Never overwrite, discard or mix in uncommitted changes that are not yours.
- **No push and no EXE build.** Check with tests, type checks, linters or a development run.
- **Few changes**: do not split a three-file script into ten folders. Public APIs, command line flags, exported packages and entry points keep their names, unless the plan names the breaking change.
- **Git history**: move tracked files with `git mv`, never delete and recreate them, so `git log --follow` keeps working.
- **Leftover files** fall into three groups:
  - **A, disposable**: logs and scratch files that are provably throwaway. List them in the plan before deleting.
  - **B, uncertain**: old scripts (`*_old.*`, `*.bak`), outdated docs and plans, duplicates, unused assets, untracked user files, build output the user may still need. Never delete them on your own. List them in a `Delete-Request` with path, size, last change, why they look obsolete, and the risk.
  - **C, never touch**: source in use, tests, lockfiles and manifests (`ant.lock`, `package.json`, `Cargo.lock`, `pyproject.toml`), `.env` and other secrets, databases, datasets, `.git\`, `access-policy.toml`.
- **Portable files**: no user names or absolute paths; use `$PSScriptRoot`, `%~dp0`, `import.meta.dirname` or `%USERPROFILE%`. JavaScript and TypeScript run with ANT. Never print `.env` values.

### 2. Look (read-only)

1. `radiant map .` shows the tree, public symbols and Git state; `radiant trail .` sorts untracked files into A and B. Without Radiant: `Get-ChildItem -Depth 3` and `git ls-files`.
2. Look for:
   - loose scripts, test probes, notes, exports and `.log`, `.tmp` or `.bak` files in the project root;
   - source, tests, docs and scripts mixed together;
   - absolute paths in scripts and configs;
   - a missing, outdated or bloated `README.md`, `AGENTS.md` or `.gitignore`;
   - broken links and old commands in the docs;
   - duplicate configs and replaced modules.
3. Run the project's checks (`tesla run .`, otherwise its own tests and linter) and note the result, to prove later that nothing broke.

### 3. Plan, then wait for approval

(Antigravity: a plan with `RequestFeedback: true`; Claude Code: plan mode.)

1. **Layout** that fits the stack and size:
   - ANT: `src/`, `test/`, `scripts/`, `docs/`, and in the root `package.json`, `ant.lock`, `README.md`, `AGENTS.md`, `.gitignore`
   - Rust: the usual Cargo layout (`src/`, `src/bin/`, `tests/`, `docs/`), or a workspace for several crates
   - Python: `src/<pkg>/` or `<pkg>/`, `tests/`, `scripts/`, `docs/`, `pyproject.toml`, an ignored `.venv/`
   - Several components: one folder each, with its own short `README.md` and `AGENTS.md`
2. **Moves**, before → after: every file or folder, tracked (`git mv`) or untracked (`Move-Item`), and why.
3. **References to update**: imports, `package.json` scripts, `Cargo.toml` paths, `pyproject.toml` entry points, `.ps1` and `.cmd` launchers, CI, Markdown links, and the launch profile in `library.json`.
4. **`Delete-Request`** with every B file.

### 4. Move

1. Create the folders. Use `git mv` for tracked files. Move approved untracked files with `Move-Item`, after checking that nothing exists at the target.
2. Update every reference from the plan, and make absolute paths relative.
3. `.gitignore` covers build, cache, temporary and secret files (`node_modules/`, `target/`, `.venv/`, `__pycache__/`, `.next/`, `.env`, `*.log`, `*.tmp`) and keeps lockfiles tracked. `README.md` and `AGENTS.md` describe the new structure with tested commands.
4. Delete only A files and approved `Delete-Request` items.
5. In the projects folder (`Downloads\Projects`): update the launch profile if the start command or its folder (`cwd_subpath`) changed, then run `dyson sync` and `dyson validate`.

### 5. Check and report

1. The checks from step 2 give the same result or a better one.
2. A search for the old names and paths finds no broken import, script or link.
3. `git status --short` and `git diff --stat` show the moves as renames and nothing unintended.
4. `dyson validate` exits 0, if the project is in the projects folder.
5. Report briefly: the new layout, the check results, and open `Delete-Request` items.
