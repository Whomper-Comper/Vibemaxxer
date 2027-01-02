---
title: T3 Code
subtitle: What Vibemaxxer adds to the app that runs several coding agents side by side.
category: Guide
icon: layers
---

[T3 Code](https://t3.codes) uses the Claude Code and Antigravity on your computer, so your rules, skills and playbooks are there without an import.

## Safety Guard and Pings

Both work in every chat. Antigravity has a separate profile inside T3 Code, and `vibemaxxer sync` installs them there too. `vibemaxxer status` lists it as "Antigravity in T3". T3 Code's own buttons and tools for pull requests also go through the guard when an agent uses them.

## Project Actions

`dyson setup` writes a `t3.json` with the run and test commands of a project. Open the project's action menu in T3 Code: under **From t3.json**, one click adds each command as an action.

```json
{
  "scripts": [
    { "id": "dev", "name": "Dev server", "command": "ant dev", "icon": "play", "runOnWorktreeCreate": false },
    { "id": "test", "name": "Tests", "command": "tesla run . --changed", "icon": "test", "runOnWorktreeCreate": false }
  ]
}
```

## Handoffs

When you ask for a handoff, the agent writes `HANDOFF.md` and opens the next chat in the same project. The new chat reads the file, tells you where things stand, and waits for your go.

## Black Theme

A flat black theme with square corners, in the colours of the window apps: [t3-code.json](https://github.com/Whomper-Comper/Vibemaxxer/blob/main/utils/gui-theme/t3-code.json). Ask an agent in T3 Code:

```text
Apply utils/gui-theme/t3-code.json as the T3 Code theme "vibemaxxer".
```

To go back, choose another theme under **Settings → Appearance**.
