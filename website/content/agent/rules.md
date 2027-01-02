---
title: Rules
subtitle: One short file that Antigravity and Claude Code load into every chat.
category: For Agents
icon: file-text
---

The source is [`Agent-Instructions/rules/AGENTS.md`](https://github.com/Whomper-Comper/Vibemaxxer/blob/main/Agent-Instructions/rules/AGENTS.md). `vibemaxxer sync` installs it for each agent.

| Topic | In short |
| --- | --- |
| **Know the project first** | Check `git status` and the project's instructions before changing anything, and read nothing twice |
| **Git** | Local commits are fine. Pushing needs your word, except for changes to documentation only. No AI credit in commits |
| **EXE builds** | Only when you ask for one |
| **"Optimize and bughunt"** | Permission to find, fix and verify problems without asking about each step |
| **Docs** | Updated before every push, in the same commit |
| **Replies** | Short and plain: what changed, whether the checks passed, what you need to decide |
| **JavaScript and TypeScript** | Run with ANT |
| **Handoffs and cleanup** | `HANDOFF.md` for the next chat. Uncertain files are listed for you, never deleted |
| **Verify** | Nothing is "done" without a real check |
| **Scope and secrets** | Only what you asked for, and no secrets in output or commits |
| **Two strikes** | After two failures, stop guessing and find the cause |
| **Windows** | Commands that work in PowerShell 5.1, free ports, Firefox |
| **Dependencies** | Built-in features before new packages |
| **Discord** | Pings come from a hook; policy files are off limits |
| **Design** | Flat black, thin borders, square corners, natural wording |
| **Projects folder** | One folder for every agent, kept up to date with [Dyson](/cli/dyson) |

## "Work Is Finished"

Reply with these words when you are happy with a result. The agent then builds the final EXE if the project has one, updates the docs, pushes to GitHub and clears build files. It still asks before it deletes logs or worktrees.
