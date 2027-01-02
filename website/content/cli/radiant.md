---
title: Radiant
subtitle: Understand a repository quickly, and find unfinished work in all of them.
category: Commands
icon: radar
---

- ⚡ `radiant map .` shows files, languages, docs, public functions and the Git state, in at most 120 lines (`--budget`)
- ⚡ `radiant diff .` sums up staged, unstaged, untracked and unpushed changes
- ⚡ `radiant watch --only-alerts` looks through all your repositories and lists those with changes, unpushed commits, stashes, extra worktrees, or a Git address that is not private
- ⚡ `radiant trail .` collects the facts for a handoff: Git state, new TODO notes, open ports, and untracked files sorted into "safe to delete" and "ask first"

Useful options:

| Command | Options |
| --- | --- |
| `map` | `--depth 4`, `--no-symbols`, `--no-git` |
| `watch` | `--root <folder>`, `--with-sizes`, `--fail-on-alerts` |
| `trail` | `--write HANDOFF.md`, `--force`, `--no-ports` |

Radiant changes nothing, except that `trail --write` creates the file you name. E-mail addresses are never printed.
