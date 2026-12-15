---
name: windows-exe-release
description: >-
  Safe Windows executable/installer build and smoke-test checklist. ONLY
  activate when the user explicitly requests building an .exe, installer, or
  standalone executable (Rule 3). Never activate on normal code edits, bugfixes,
  or pushes.
---

# Windows EXE Release Checklist (Explicit Request Only)

> **HARD GATE (Rule 3):** Only run this skill when the user explicitly requested an `.exe` or Windows installer build in the current task. Never run it as part of general bugfixing, optimization, or pushing.

## 1. Pre-Build Checks
1. Confirm the exact build tool and entry point (`ant compile`, PyInstaller, Nuitka, Electron Builder, Tauri, Inno Setup, etc.).
2. Run verification checks first (`cargo test`, `cargo clippy`, or `vibetest run . --mode full --strict --json`) so broken code is not packaged.
3. Verify `.gitignore` excludes generated `.exe` / `dist/` / `build/` artifacts unless the repo explicitly tracks them.

## 2. Build the Executable
- For ANT JS/TS: `ant compile <entry> -o <outfile.exe>`
- For Python / Electron / Tauri / Rust: run the project's documented release command.
- Keep output in the project's expected release folder (e.g., `dist/` or `release/`).

## 3. Smoke-Test the Artifact
1. Verify the output file exists, is non-empty, and record its file size and SHA-256 hash (`Get-FileHash <exe> -Algorithm SHA256`).
2. Run a safe non-destructive smoke check when supported (e.g., `--version` or `--help`) to confirm the binary launches cleanly without missing DLLs or runtime errors.

## 4. Boundaries
- Building an EXE does **not** authorize pushing or publishing releases to GitHub — **except** when the user says **`"work is finished"`** (Rule 2), which authorizes building & smoke-testing the final release `.exe` first, then running `docs-sync` + `finish-push.mjs push --clean-builds` (preserving all `target/release/*.exe` files), and asking before clearing logs/worktrees. Report the output path, size, SHA-256 hash, and smoke-test result briefly.
