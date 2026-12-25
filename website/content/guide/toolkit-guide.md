---
title: Toolkit Guide
subtitle: Non-negotiable invariants, ANT/Windows pitfalls, and extension checklists.
category: Guide
icon: wrench
---

## Non-Negotiable Engineering Invariants

1. **Zero Personal Info or Secrets in Tracked Files**: Never commit real Windows usernames, emails, Discord IDs, tokens, `.env`, or live `access-policy.toml`. Always use `%USERPROFILE%`, `~`, `os.homedir()`, or synthetic placeholders (`YOUR_USER`, `testuser`, `default`).
2. **Token Budgets**: Keep `Agent-Instructions/rules/AGENTS.md` well under `19,000` B warn / `24,000` B hard cap (target `< 10,000` B). Keep root `AGENTS.md` `< 4,000` B and each skill header `< 260` B.
3. **Rule 3 Release EXE Gate**: Never run `cargo build --release` or `ant compile` during routine edits/tests unless explicitly requested or `"work is finished"`.
4. **Surgical Release `.exe` Preservation**: Clean Rust `target/` surgically (`target/debug` + release intermediates) and always verify surviving `target/release/*.exe` and `*.dll` files have `size > 0`.
5. **Rule 15 Pure-Black Zero-Glow UI**: `#070708` canvas, `#111114` panels, `#15151a` inputs, `1px` borders (`#1b1b20`/`#232329`), `0px`–`4px` corners, zero glow/shadows.
6. **Windows Safety Primitives**: Skip NTFS junctions/reparse points (`0x0400`), pass `CREATE_NO_WINDOW` (`0x0800_0000`), and manage child trees via Windows Job Objects.
7. **Compact JSON Contract**: Agent-facing CLIs emit a single compact JSON object/array on `stdout` for `--json` and never leak secret values.

## Verified Platform Pitfalls

| Runtime | Verified Pitfall | Required Pattern |
| --- | --- | --- |
| **ANT before 18.x (Windows)** | `spawnSync(..., { cwd })` ignores `options.cwd` | Pass explicit path args (`git -C <dir>`, `--repo <dir>`) |
| **ANT 18.1 (Windows)** | `pathToFileURL` is unusable; `renameSync` fails if the target exists | Relative imports; write or remove the target first |
| **ANT** | No `node:test`, `ant:test`, or `ant:sqlite` | Use `node:assert/strict` in `tests/*_test.mjs` |
| **PowerShell 5.1** | Mangles quotes in multiline `ant -e`; no `&&`/`||` | Write `.mjs`/`.ts` scripts; use `;` + `$LASTEXITCODE` |
| **Git on Windows** | `git status --porcelain` lines start with a space | Split lines without calling `.trim()` on full stdout |
| **Windows NTFS** | Compatibility junctions cause infinite recursion | Check `FILE_ATTRIBUTE_REPARSE_POINT (0x0400)` before descending |
