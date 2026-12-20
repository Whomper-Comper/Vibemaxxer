---
title: Radiant
subtitle: Repo intelligence, Git diff summary, parallel multi-repo sentinel & Rule 8 handoff trail.
category: CLIs
icon: radar
---

Crate: `utils/radiant/` (Rust 2024 + `rayon`). Embeds `magnetar` directly as a path crate for zero-subprocess Win32 listening-port detection.

## Subcommands

- ⚡ `radiant map [dir] [--budget 120] [--depth 4] [--no-symbols] [--no-git] [--json|--md]` — `.gitignore`-aware tree, detected stacks, root-prioritized key docs/entrypoints, public symbols (Rust/JS/TS/Python, capped at `<= 140` chars/line), and Git summary.
- ⚡ `radiant diff [dir] [--json|--md]` — staged, unstaged, untracked, unpushed commits, and `diff --stat`.
- ⚡ `radiant watch [--root <dir>...] [--only-alerts] [--with-sizes] [--fail-on-alerts] [--json]` — parallel scan across `Vibecode-QOL`, `Downloads\Antigravity`, and `library.json`; flags unpushed commits, dirty trees, stashes, secondary worktrees, detached HEAD, and non-noreply Git emails (never leaks raw emails).
- ⚡ `radiant trail [dir] [--write <file>] [--force] [--no-ports] [--json|--md]` — Rule 8 handoff generator combining Git state, newly added `TODO`/`FIXME`/`HACK`/`todo!`/`unimplemented!` markers, live project ports, and Tier A (safe temp) vs. Tier B (`Delete-Request`) untracked triage.
