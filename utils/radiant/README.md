# Radiant

Pure-Rust repo intelligence CLI combining budget-capped repo mapping, Git diff summaries, parallel multi-repo watch, and Rule 8 handoff trails.

Plain text is the default and written for people and agents; add `--json` when a script parses the result.

## Commands

```powershell
# Repo map (tree, stacks, key docs, public symbols, git snapshot)
radiant map . --budget 120

# Compact summary of staged, unstaged, untracked, and unpushed Git changes
radiant diff .

# Parallel multi-repo watch across Vibecode-QOL & the projects folder
radiant watch --only-alerts
radiant watch --with-sizes

# Rule 8 handoff trail (Git state, new TODO/FIXMEs, active ports via Magnetar, Tier A/B triage)
radiant trail .
radiant trail . --write HANDOFF.md --force
```
