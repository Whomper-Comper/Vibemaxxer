# Radiant

Pure-Rust repo intelligence CLI combining budget-capped repo mapping, Git diff summaries, parallel multi-repo watch, and Rule 8 handoff trails.

## Commands

```powershell
# Token-efficient repo map (tree, stacks, key docs, public symbols, git snapshot)
radiant map . --budget 120
radiant map . --json

# Compact summary of staged, unstaged, untracked, and unpushed Git changes
radiant diff . --json

# Parallel multi-repo watch across Vibecode-QOL & Downloads\Antigravity
radiant watch --only-alerts --json
radiant watch --with-sizes

# Rule 8 handoff trail (Git state, new TODO/FIXMEs, active ports via Magnetar, Tier A/B triage)
radiant trail .
radiant trail . --write HANDOFF.md --force
```
